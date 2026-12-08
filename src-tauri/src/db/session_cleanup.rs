//! 空会话清理:判断会话是否「过旧」并按宽限期删除。
//!
//! 拆出独立模块,避免 sessions.rs 超出单文件行数预算。

use rusqlite::OptionalExtension;

use crate::db;

/// 解析会话时间字段,兼容两种历史格式:
/// RFC3339(带时区偏移)与 `YYYY-MM-DD HH:mm:ss`(本地墙钟)。
/// 解析失败返回 None —— 这类脏数据不参与清理,避免误删。
fn parse_ts(raw: &str) -> Option<chrono::DateTime<chrono::Local>> {
    let raw = raw.trim();
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(raw) {
        return Some(dt.with_timezone(&chrono::Local));
    }
    let naive = chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%d %H:%M:%S").ok()?;
    use chrono::TimeZone;
    // 夏令时歧义取较早解释:宁可晚删,不可误删
    chrono::Local.from_local_datetime(&naive).earliest()
}

/// `updated` 是否早于 `now - grace_secs`。
///
/// 不能直接比较字符串:空格格式与 RFC3339 的字典序不同,
/// 「2026-12-07 11:40」会排在「2026-12-07T10:40」之前,导致刚更新的会话被误删。
pub(crate) fn is_stale(
    updated: &str,
    now: chrono::DateTime<chrono::Local>,
    grace_secs: i64,
) -> bool {
    let Some(ts) = parse_ts(updated) else {
        return false;
    };
    ts < now - chrono::Duration::seconds(grace_secs.max(0))
}

/// 仅当会话没有任何消息且已过宽限期时删除,返回是否已删。空对话默认不保留。
/// 宽限期避免误删「刚创建还没发第一条消息」的会话:
/// React StrictMode 开发模式下 effect 会执行「挂载→清理→再挂载」,
/// 离开页触发的 removeIfEmpty 若无宽限会把当前正在使用的新会话秒删。
pub fn delete_if_empty(id: &str) -> Result<bool, String> {
    const GRACE_SECS: i64 = 60;
    let conn = db::conn().lock().map_err(|e| e.to_string())?;
    let cnt: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM messages WHERE session_id=?1",
            [id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if cnt > 0 {
        return Ok(false);
    }
    let updated: Option<String> = conn
        .query_row("SELECT updated FROM sessions WHERE id=?1", [id], |r| {
            r.get(0)
        })
        .optional()
        .map_err(|e| e.to_string())?;
    let Some(updated) = updated else {
        return Ok(false);
    };
    if !is_stale(&updated, chrono::Local::now(), GRACE_SECS) {
        return Ok(false);
    }
    // 带上 updated 快照做乐观校验:期间若有人更新会话(例如刚发第一条消息),不删
    let n = conn
        .execute(
            "DELETE FROM sessions WHERE id=?1 AND updated=?2",
            rusqlite::params![id, updated],
        )
        .map_err(|e| e.to_string())?;
    Ok(n > 0)
}

/// 批量清理空会话(0 条消息且 updated 早于 grace_secs 秒前),返回被删会话 id 列表。
/// grace 避免误删「刚创建还没发第一条消息」的会话(先建会话后发消息的链路)。
pub fn prune_empty(grace_secs: i64) -> Result<Vec<String>, String> {
    let conn = db::conn().lock().map_err(|e| e.to_string())?;
    let now = chrono::Local::now();
    let mut stmt = conn
        .prepare(
            "SELECT id, updated FROM sessions WHERE archived=0 \
             AND NOT EXISTS (SELECT 1 FROM messages WHERE messages.session_id = sessions.id)",
        )
        .map_err(|e| e.to_string())?;
    let rows: Vec<(String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    drop(stmt);
    let mut out = Vec::new();
    for (id, updated) in rows {
        if !is_stale(&updated, now, grace_secs) {
            continue;
        }
        let n = conn
            .execute("DELETE FROM sessions WHERE id=?1", [&id])
            .map_err(|e| e.to_string())?;
        if n > 0 {
            out.push(id);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod cleanup_tests {
    use super::is_stale;
    use chrono::{Duration, SecondsFormat, TimeZone};

    fn now() -> chrono::DateTime<chrono::Local> {
        chrono::Local
            .with_ymd_and_hms(2026, 12, 7, 12, 0, 0)
            .unwrap()
    }

    fn space_at(dt: chrono::DateTime<chrono::Local>) -> String {
        dt.format("%Y-%m-%d %H:%M:%S").to_string()
    }

    #[test]
    fn space_format_recent_session_is_not_stale() {
        // 回归:空格格式曾按字符串比较,被误判为「很旧」而删掉刚更新的空会话
        let t = now();
        assert!(!is_stale(&space_at(t - Duration::seconds(30)), t, 60));
        assert!(!is_stale(&space_at(t - Duration::minutes(5)), t, 300));
    }

    #[test]
    fn rfc3339_and_utc_recent_session_is_not_stale() {
        let t = now();
        let rfc = (t - Duration::seconds(30)).to_rfc3339();
        assert!(!is_stale(&rfc, t, 60));
        let z = (t - Duration::seconds(30))
            .with_timezone(&chrono::Utc)
            .to_rfc3339_opts(SecondsFormat::Secs, true);
        assert!(!is_stale(&z, t, 60));
    }

    #[test]
    fn old_session_is_stale_in_both_formats() {
        let t = now();
        assert!(is_stale(&space_at(t - Duration::minutes(10)), t, 60));
        assert!(is_stale(&(t - Duration::minutes(10)).to_rfc3339(), t, 60));
    }

    #[test]
    fn unparsable_timestamp_is_never_stale() {
        let t = now();
        assert!(!is_stale("garbage-updated", t, 60));
        assert!(!is_stale("", t, 60));
        // 0 宽限期也不应误删无法解析的行
        assert!(!is_stale("not-a-date", t, 0));
    }
}
