//! 重复任务 tick 补生成(P1-3 / B10)。
//!
//! 规则(纯函数 `next_due`):
//! - 扫所有 `recurrence` 非空的任务(status NOT IN done/failed/cancelled);
//! - 解析 recurrence JSON:`{"freq":"daily|weekday|weekly|monthly|interval","interval_days":N,"last_generated":"..."}`
//! - 基于 `last_generated`(或 `created`)算出下一次应生成的时刻;
//! - 若 next <= now,则"补生成"一个新任务(复制 title/goal/session_id,新 id,status=pending);
//! - 兜底:错过再多周期也只补最新 1 个实例(防止电脑关机一周后任务列表爆炸);
//! - 生成后回写原任务的 `recurrence.last_generated = now`。

use chrono::{DateTime, Datelike, Utc};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

/// 重复规则(与 V63 `tasks.recurrence` JSON 对齐)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecurrenceRule {
    /// daily / weekday / weekly / monthly / interval
    pub freq: String,
    /// freq=interval 时的间隔天数;其他 freq 忽略。
    #[serde(default)]
    pub interval_days: Option<i64>,
    /// 上一次生成时间 RFC3339;None = 从未生成,用 created 兜底。
    #[serde(default)]
    pub last_generated: Option<String>,
}

/// 计算下一次应生成的时刻(UTC)。
/// 给定期望基准锚点(now 或 last_generated),按 freq 推进一个周期。
pub fn next_due(rule: &RecurrenceRule, anchor: DateTime<Utc>) -> Result<DateTime<Utc>, String> {
    match rule.freq.as_str() {
        "daily" => Ok(anchor + chrono::Duration::days(1)),
        "weekday" => {
            // 跳过周末:周一~周五才算
            let mut next = anchor + chrono::Duration::days(1);
            while next.weekday().number_from_monday() > 5 {
                next += chrono::Duration::days(1);
            }
            Ok(next)
        }
        "weekly" => Ok(anchor + chrono::Duration::weeks(1)),
        "monthly" => {
            // 简单加 30 天(不处理月末边界,避免 2/29 等复杂逻辑)
            Ok(anchor + chrono::Duration::days(30))
        }
        "interval" => {
            let n = rule.interval_days.unwrap_or(7).max(1);
            Ok(anchor + chrono::Duration::days(n))
        }
        other => Err(format!("未知 freq: {other}")),
    }
}

/// 数据库侧扫描:捞出所有需要补生成的重复任务。
/// 返回 (原任务, 解析后的规则) 列表。
pub fn scan_due(conn: &Connection, now: DateTime<Utc>) -> Result<Vec<(String, RecurrenceRule, String)>, String> {
    let mut st = conn
        .prepare(
            "SELECT id, recurrence FROM tasks
              WHERE recurrence IS NOT NULL AND recurrence <> ''
                AND status NOT IN ('done','failed','cancelled')",
        )
        .map_err(|e| format!("recurrence 扫描失败: {e}"))?;
    let rows = st
        .query_map([], |r| {
            let id: String = r.get(0)?;
            let recurrence: String = r.get(1)?;
            Ok((id, recurrence))
        })
        .map_err(|e| format!("recurrence 行读取失败: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        let (id, recurrence) = row.map_err(|e| format!("recurrence 行解析失败: {e}"))?;
        let rule: RecurrenceRule = match serde_json::from_str(&recurrence) {
            Ok(r) => r,
            Err(_) => continue, // 脏 JSON 跳过,不炸
        };
        // 计算锚点:last_generated 优先,否则用 created
        let anchor = rule
            .last_generated
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc))
            .or_else(|| {
                conn.query_row(
                    "SELECT created FROM tasks WHERE id = ?1",
                    [&id],
                    |r| r.get::<_, String>(0),
                )
                .ok()
                .and_then(|c| DateTime::parse_from_rfc3339(&c).ok())
                .map(|d| d.with_timezone(&Utc))
            })
            .unwrap_or(now);
        let next = next_due(&rule, anchor)?;
        if next <= now {
            out.push((id, rule, anchor.to_rfc3339()));
        }
    }
    Ok(out)
}

/// 补生成:复制原任务的 title/goal/session_id,新 id,status=pending,并回写原任务的 last_generated。
pub fn generate_instance(
    conn: &Connection,
    original_id: &str,
    new_last_generated: DateTime<Utc>,
) -> Result<String, String> {
    // 读原任务
    let (session_id, title, goal, priority): (String, String, String, String) = conn
        .query_row(
            "SELECT session_id, title, goal, priority FROM tasks WHERE id = ?1",
            [original_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .map_err(|e| format!("读原任务失败: {e}"))?;
    let new_id = uuid::Uuid::new_v4().to_string();
    let now_str = new_last_generated.to_rfc3339();
    conn.execute(
        "INSERT INTO tasks(id, session_id, title, goal, status, priority, phase, created, updated)
         VALUES(?1, ?2, ?3, ?4, 'pending', ?5, 'executing', ?6, ?6)",
        rusqlite::params![new_id, session_id, title, goal, priority, now_str],
    )
    .map_err(|e| format!("补生成任务失败: {e}"))?;
    // 回写原任务的 last_generated
    let current_recurrence: String = conn
        .query_row(
            "SELECT recurrence FROM tasks WHERE id = ?1",
            [original_id],
            |r| r.get(0),
        )
        .map_err(|e| format!("读 recurrence 失败: {e}"))?;
    let mut rule: RecurrenceRule = serde_json::from_str(&current_recurrence)
        .map_err(|e| format!("recurrence JSON 非法: {e}"))?;
    rule.last_generated = Some(now_str.clone());
    let new_recurrence = serde_json::to_string(&rule).map_err(|e| format!("recurrence 序列化失败: {e}"))?;
    conn.execute(
        "UPDATE tasks SET recurrence = ?1, updated = ?2 WHERE id = ?3",
        rusqlite::params![new_recurrence, now_str, original_id],
    )
    .map_err(|e| format!("回写 last_generated 失败: {e}"))?;
    Ok(new_id)
}

/// 单次 tick 调用:扫所有到期的重复任务 → 每个补 1 个实例。返回生成的实例数。
pub fn run_once(app: &tauri::AppHandle) -> usize {
    if !crate::db::is_initialized() {
        return 0;
    }
    let now = Utc::now();
    let due = {
        let Ok(conn) = crate::db::conn().lock() else {
            return 0;
        };
        match scan_due(&conn, now) {
            Ok(v) => v,
            Err(e) => {
                log::warn!("recurrence 扫描失败: {e}");
                return 0;
            }
        }
    };
    let mut generated = 0;
    for (original_id, _rule, _anchor) in due {
        let Ok(conn) = crate::db::conn().lock() else {
            break;
        };
        match generate_instance(&conn, &original_id, now) {
            Ok(_new_id) => {
                generated += 1;
            }
            Err(e) => {
                log::warn!("补生成任务 {original_id} 失败: {e}");
            }
        }
    }
    if generated > 0 {
        super::island_bump(app);
    }
    generated
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::schema;
    use chrono::TimeZone;

    fn mem() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        schema::migrate(&c).unwrap();
        c
    }

    #[test]
    fn next_due_all_freqs() {
        let anchor = Utc.with_ymd_and_hms(2026, 12, 14, 9, 0, 0).unwrap(); // 周一
        assert_eq!(next_due(&RecurrenceRule { freq: "daily".into(), interval_days: None, last_generated: None }, anchor).unwrap(), anchor + chrono::Duration::days(1));
        assert_eq!(next_due(&RecurrenceRule { freq: "weekly".into(), interval_days: None, last_generated: None }, anchor).unwrap(), anchor + chrono::Duration::weeks(1));
        assert_eq!(next_due(&RecurrenceRule { freq: "interval".into(), interval_days: Some(3), last_generated: None }, anchor).unwrap(), anchor + chrono::Duration::days(3));
        // weekday:周一 → 周二
        let weekday_rule = RecurrenceRule { freq: "weekday".into(), interval_days: None, last_generated: None };
        assert_eq!(next_due(&weekday_rule, anchor).unwrap(), anchor + chrono::Duration::days(1));
        // weekday:周五 → 下周一(跳过周末)
        let friday = Utc.with_ymd_and_hms(2026, 12, 18, 9, 0, 0).unwrap(); // 周五
        let next = next_due(&weekday_rule, friday).unwrap();
        assert_eq!(next.weekday().number_from_monday(), 1); // 周一
    }

    #[test]
    fn scan_due_picks_up_overdue_tasks() {
        let conn = mem();
        let now = Utc::now();
        // 创建一个重复任务:last_generated 是 2 天前 → next = 1 天前 <= now
        let old = (now - chrono::Duration::days(2)).to_rfc3339();
        let recurrence = serde_json::to_string(&RecurrenceRule {
            freq: "daily".into(),
            interval_days: None,
            last_generated: Some(old),
        })
        .unwrap();
        conn.execute(
            "INSERT INTO tasks(id, session_id, title, goal, status, priority, phase, created, updated, recurrence)
             VALUES('t-rep','s1','每日站会','','running','normal','executing',?1,?1,?2)",
            rusqlite::params![now.to_rfc3339(), recurrence],
        )
        .unwrap();
        // 未到期的:last_generated 是 1 小时前 → next = 23 小时后 > now
        let recent = (now - chrono::Duration::hours(1)).to_rfc3339();
        let recurrence2 = serde_json::to_string(&RecurrenceRule {
            freq: "daily".into(),
            interval_days: None,
            last_generated: Some(recent),
        })
        .unwrap();
        conn.execute(
            "INSERT INTO tasks(id, session_id, title, goal, status, priority, phase, created, updated, recurrence)
             VALUES('t-fresh','s1','新鲜任务','','running','normal','executing',?1,?1,?2)",
            rusqlite::params![now.to_rfc3339(), recurrence2],
        )
        .unwrap();
        // 已完成的重复任务不扫
        let recurrence3 = serde_json::to_string(&RecurrenceRule {
            freq: "daily".into(),
            interval_days: None,
            last_generated: Some((now - chrono::Duration::days(2)).to_rfc3339()),
        })
        .unwrap();
        conn.execute(
            "INSERT INTO tasks(id, session_id, title, goal, status, priority, phase, created, updated, recurrence)
             VALUES('t-done','s1','已完成','','done','normal','executing',?1,?1,?2)",
            rusqlite::params![now.to_rfc3339(), recurrence3],
        )
        .unwrap();

        let due = scan_due(&conn, now).unwrap();
        let ids: Vec<&str> = due.iter().map(|(id, _, _)| id.as_str()).collect();
        assert!(ids.contains(&"t-rep"));
        assert!(!ids.contains(&"t-fresh"));
        assert!(!ids.contains(&"t-done"));
    }

    #[test]
    fn generate_instance_copies_and_updates_last_generated() {
        let conn = mem();
        let now = Utc::now();
        let old = (now - chrono::Duration::days(2)).to_rfc3339();
        let recurrence = serde_json::to_string(&RecurrenceRule {
            freq: "daily".into(),
            interval_days: None,
            last_generated: Some(old.clone()),
        })
        .unwrap();
        conn.execute(
            "INSERT INTO tasks(id, session_id, title, goal, status, priority, phase, created, updated, recurrence)
             VALUES('t-orig','s1','每日站会','同步进度','running','high','executing',?1,?1,?2)",
            rusqlite::params![now.to_rfc3339(), recurrence],
        )
        .unwrap();
        let new_id = generate_instance(&conn, "t-orig", now).unwrap();
        assert_ne!(new_id, "t-orig");
        // 新任务字段复制正确
        let (session_id, title, goal, status, priority): (String, String, String, String, String) = conn
            .query_row(
                "SELECT session_id, title, goal, status, priority FROM tasks WHERE id = ?1",
                [&new_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap();
        assert_eq!(session_id, "s1");
        assert_eq!(title, "每日站会");
        assert_eq!(goal, "同步进度");
        assert_eq!(status, "pending");
        assert_eq!(priority, "high");
        // 原任务的 last_generated 已更新为 now
        let updated_recurrence: String = conn
            .query_row(
                "SELECT recurrence FROM tasks WHERE id = 't-orig'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let rule: RecurrenceRule = serde_json::from_str(&updated_recurrence).unwrap();
        assert!(rule.last_generated.is_some());
        assert_ne!(rule.last_generated.unwrap(), old);
    }
}
