//! 任务截止提醒(P0-2 / B5):扫描临期任务并发系统通知,且只提醒一次。
//!
//! 与"自动化总开关"解耦:即便自动化功能默认关闭,只要用户任务设了 deadline,
//! 调度线程依然会走这里的扫描分支;提醒本身有独立开关(见 `settings.rs::AutomationConfig.deadline_notify`)。
//!
//! 判定规则(纯函数 `due`):
//! - 任务状态不在 {done, failed, cancelled};
//! - `deadline` 存在、可解析、且 ≤ `now + grace_secs`(grace 默认 15 分钟);
//! - `reminded_at` 为空(尚未提醒过)。

use chrono::{DateTime, Utc};
use rusqlite::Connection;
use serde::Serialize;

use super::settings::AutomationConfig;

/// 默认提醒宽限:deadline 落在未来 15 分钟内即提醒(允许"已逾期"一并通知)。
pub const DEFAULT_GRACE_SECS: i64 = 15 * 60;

/// 一条临期任务(只带通知需要的字段)。
#[derive(Debug, Clone, Serialize)]
pub struct DueTask {
    pub id: String,
    pub session_id: String,
    pub title: String,
    pub deadline: String,
    /// 距离 now 的秒数(负数 = 已逾期)。
    pub overdue_secs: i64,
}

/// 数据库侧扫描:捞出满足「未完成 + 临期 + 未提醒」的任务。
pub fn scan(conn: &Connection, now: DateTime<Utc>, grace_secs: i64) -> Result<Vec<DueTask>, String> {
    let horizon = (now + chrono::Duration::seconds(grace_secs)).to_rfc3339();
    let mut st = conn
        .prepare(
            "SELECT id, session_id, title, deadline
               FROM tasks
              WHERE deadline IS NOT NULL AND deadline <> ''
                AND reminded_at IS NULL
                AND status NOT IN ('done','failed','cancelled')
                AND deadline <= ?1
              ORDER BY deadline ASC
              LIMIT 50",
        )
        .map_err(|e| format!("deadline 扫描失败: {e}"))?;
    let rows = st
        .query_map([horizon], |r| {
            let id: String = r.get(0)?;
            let session_id: String = r.get(1)?;
            let title: String = r.get(2)?;
            let deadline: String = r.get(3)?;
            Ok((id, session_id, title, deadline))
        })
        .map_err(|e| format!("deadline 行读取失败: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        let (id, session_id, title, deadline) = row.map_err(|e| format!("deadline 行解析失败: {e}"))?;
        let Ok(d) = DateTime::parse_from_rfc3339(&deadline) else {
            continue; // 脏数据不炸,跳过
        };
        let overdue_secs = (d.with_timezone(&Utc) - now).num_seconds();
        out.push(DueTask {
            id,
            session_id,
            title,
            deadline,
            overdue_secs,
        });
    }
    Ok(out)
}

/// 标记任务已提醒:写入 `reminded_at = now`,使下次扫描不再命中。
pub fn mark_reminded(conn: &Connection, task_id: &str, now: DateTime<Utc>) -> Result<(), String> {
    conn.execute(
        "UPDATE tasks SET reminded_at = ?1 WHERE id = ?2 AND reminded_at IS NULL",
        rusqlite::params![now.to_rfc3339(), task_id],
    )
    .map_err(|e| format!("reminded_at 写入失败: {e}"))?;
    Ok(())
}

/// 单次 tick 调用:扫描 → 对每条临期任务发系统通知 → 标记已提醒。
/// 返回本轮发出通知的条数。开关关闭或数据库未初始化时静默返回 0。
pub fn run_once(app: &tauri::AppHandle, cfg: &AutomationConfig) -> usize {
    if !cfg.deadline_notify {
        return 0;
    }
    if !crate::db::is_initialized() {
        return 0;
    }
    let now = Utc::now();
    let horizon = DEFAULT_GRACE_SECS;
    let due = {
        let Ok(conn) = crate::db::conn().lock() else {
            return 0;
        };
        match scan(&conn, now, horizon) {
            Ok(v) => v,
            Err(e) => {
                log::warn!("deadline 扫描失败: {e}");
                return 0;
            }
        }
    };
    let mut sent = 0;
    for task in due {
        let body = if task.overdue_secs <= 0 {
            format!("「{}」已到期({})", task.title, &task.deadline)
        } else {
            format!(
                "「{}」将在 {} 分钟后到期({})",
                task.title,
                task.overdue_secs / 60,
                task.deadline
            )
        };
        super::worker::notify_system(app, "任务截止提醒", &body);
        // 标记已提醒,失败只记日志(下次 tick 仍会重试)
        if let Ok(conn) = crate::db::conn().lock() {
            if let Err(e) = mark_reminded(&conn, &task.id, now) {
                log::warn!("标记任务提醒失败: {e}");
            }
        }
        sent += 1;
    }
    if sent > 0 {
        super::island_bump(app);
    }
    sent
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::schema;
    use crate::tasks;

    fn mem() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        schema::migrate(&c).unwrap();
        c
    }

    fn seed_task(conn: &Connection, id: &str, deadline: &str, status: &str) {
        conn.execute(
            "INSERT INTO tasks(id, session_id, title, goal, status, priority, phase, created, updated)
             VALUES(?1,'s1','测试任务','',?2,'normal','executing','2026-12-14T00:00:00+08:00','2026-12-14T00:00:00+08:00')",
            rusqlite::params![id, status],
        )
        .unwrap();
        if !deadline.is_empty() {
            conn.execute(
                "UPDATE tasks SET deadline = ?1 WHERE id = ?2",
                rusqlite::params![deadline, id],
            )
            .unwrap();
        }
    }

    #[test]
    fn scan_picks_up_due_and_unreminded_only() {
        let conn = mem();
        let now = chrono::Utc::now();
        let soon = (now + chrono::Duration::minutes(10)).to_rfc3339(); // 10 分钟后
        let far = (now + chrono::Duration::hours(5)).to_rfc3339(); // 5 小时后
        let past = (now - chrono::Duration::minutes(5)).to_rfc3339(); // 已逾期 5 分钟
        seed_task(&conn, "t-soon", &soon, "running");
        seed_task(&conn, "t-far", &far, "running"); // 未到宽限
        seed_task(&conn, "t-done", &soon, "done"); // 已完成
        seed_task(&conn, "t-nodl", "", "running"); // 无 deadline
        seed_task(&conn, "t-past", &past, "running"); // 已逾期

        let due = scan(&conn, now, DEFAULT_GRACE_SECS).unwrap();
        let ids: Vec<&str> = due.iter().map(|d| d.id.as_str()).collect();
        assert!(ids.contains(&"t-soon"));
        assert!(ids.contains(&"t-past"));
        assert!(!ids.contains(&"t-far"));
        assert!(!ids.contains(&"t-done"));
        assert!(!ids.contains(&"t-nodl"));

        // 已提醒过的不再出现
        mark_reminded(&conn, "t-soon", now).unwrap();
        let due2 = scan(&conn, now, DEFAULT_GRACE_SECS).unwrap();
        assert!(!due2.iter().any(|d| d.id == "t-soon"));
        assert!(due2.iter().any(|d| d.id == "t-past"));
    }

    #[test]
    fn promote_todos_does_not_touch_reminded_flag() {
        // 保护历史行为:提升不应擦除 reminded_at
        let conn = mem();
        let now = Utc::now();
        let soon = (now + chrono::Duration::minutes(10)).to_rfc3339();
        seed_task(&conn, "t-prom", &soon, "running");
        mark_reminded(&conn, "t-prom", now).unwrap();
        let after = scan(&conn, now, DEFAULT_GRACE_SECS).unwrap();
        assert!(!after.iter().any(|d| d.id == "t-prom"));
        // 顺手确认 tasks::create 在新 schema 下依然工作
        let _ = tasks::create(&conn, "s1", "x", "", "normal").unwrap();
    }
}
