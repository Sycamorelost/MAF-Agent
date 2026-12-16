//! 条目级版本、关系、审计与统计。
//!
//! 从 `entries.rs` 拆出,保持单文件 ≤400 行;对外仍通过 `memory::entries::*` 暴露。

use chrono::{Duration, Local};
use rusqlite::{Connection, params};

use super::entries::{AuditRow, Entry, EntryVersion, Relation, now};

/// 条目级版本保留份数(整篇 memory.md 仍保留 20 版)。
pub const ENTRY_VERSION_KEEP: i64 = 10;

/// 候选记忆默认保留天数:超时未确认则自动拒绝(软过期,不删除)。
pub const CANDIDATE_TTL_DAYS: i64 = 30;

/// 把超过 TTL 仍未确认的候选标记为 rejected;返回处理条数。
///
/// 只做状态流转,不动正文与版本,审计记录便于追溯。
pub fn expire_candidates(conn: &Connection, days: i64) -> Result<usize, String> {
    let days = days.clamp(1, 3650);
    let cutoff = (Local::now() - Duration::days(days)).to_rfc3339();
    let expired: Vec<(i64, String, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT id, scope, owner_id FROM memory_entries \
                 WHERE status='candidate' AND julianday(created) < julianday(?1)",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![cutoff], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())?
    };
    let ts = now();
    for (id, scope, owner_id) in &expired {
        conn.execute(
            "UPDATE memory_entries SET status='rejected', updated=?1 WHERE id=?2",
            params![ts, id],
        )
        .map_err(|e| e.to_string())?;
        audit(
            conn,
            "expire_candidate",
            scope,
            owner_id,
            Some(*id),
            &format!("超过 {days} 天未确认"),
        )?;
    }
    Ok(expired.len())
}

/// 更新前快照:写入版本并清理超出 10 份的旧版。
pub(super) fn snapshot_version(conn: &Connection, entry: &Entry, note: &str) -> Result<(), String> {
    let stored = crate::field_crypt::protect(&entry.content)?;
    conn.execute(
        "INSERT INTO memory_entry_versions(entry_id, title, content, note, created) \
         VALUES(?1,?2,?3,?4,?5)",
        params![entry.id, entry.title, stored, note, now()],
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "DELETE FROM memory_entry_versions WHERE entry_id=?1 AND id NOT IN \
         (SELECT id FROM memory_entry_versions WHERE entry_id=?1 ORDER BY id DESC LIMIT ?2)",
        params![entry.id, ENTRY_VERSION_KEEP],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_versions(conn: &Connection, entry_id: i64) -> Result<Vec<EntryVersion>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, entry_id, title, content, note, created FROM memory_entry_versions \
             WHERE entry_id=?1 ORDER BY id DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![entry_id], |r| {
            Ok(EntryVersion {
                id: r.get(0)?,
                entry_id: r.get(1)?,
                title: r.get(2)?,
                content: r.get(3)?,
                note: r.get(4)?,
                created: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;
    let mut out: Vec<EntryVersion> = rows
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    for v in &mut out {
        v.content = crate::field_crypt::reveal(&v.content)?;
    }
    Ok(out)
}

pub fn rollback_version(conn: &Connection, version_id: i64) -> Result<Entry, String> {
    let v: EntryVersion = conn
        .query_row(
            "SELECT id, entry_id, title, content, note, created FROM memory_entry_versions WHERE id=?1",
            params![version_id],
            |r| {
                Ok(EntryVersion {
                    id: r.get(0)?,
                    entry_id: r.get(1)?,
                    title: r.get(2)?,
                    content: r.get(3)?,
                    note: r.get(4)?,
                    created: r.get(5)?,
                })
            },
        )
        .map_err(|e| format!("版本不存在: {e}"))?;
    // 版本正文可能是 `enc:` 密文:先还原为明文,再由 update 按当前开关重新落盘。
    let content = crate::field_crypt::reveal(&v.content)?;
    super::entries_write::update(
        conn,
        super::entries::EntryPatch {
            id: v.entry_id,
            title: Some(v.title),
            content: Some(content),
            kind: None,
            pinned: None,
            status: None,
        },
        "rollback",
    )
}

pub fn list_relations(
    conn: &Connection,
    scope: Option<&str>,
    owner_id: Option<&str>,
) -> Result<Vec<Relation>, String> {
    let mut sql = String::from(
        "SELECT id, scope, owner_id, from_title, to_title, relation_type, source, created \
         FROM memory_relations WHERE 1=1",
    );
    let mut args: Vec<String> = Vec::new();
    if let Some(s) = scope.filter(|s| !s.is_empty()) {
        args.push(s.to_string());
        sql.push_str(&format!(" AND scope=?{}", args.len()));
    }
    if let Some(o) = owner_id {
        args.push(o.to_string());
        sql.push_str(&format!(" AND owner_id=?{}", args.len()));
    }
    sql.push_str(" ORDER BY id DESC");
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(args), |r| {
            Ok(Relation {
                id: r.get(0)?,
                scope: r.get(1)?,
                owner_id: r.get(2)?,
                from_title: r.get(3)?,
                to_title: r.get(4)?,
                relation_type: r.get(5)?,
                source: r.get(6)?,
                created: r.get(7)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

pub fn upsert_relation(
    conn: &Connection,
    scope: &str,
    owner_id: &str,
    from_title: &str,
    to_title: &str,
    relation_type: &str,
    source: &str,
) -> Result<(), String> {
    super::entries::ensure_owner(conn, scope, owner_id)?;
    if from_title.trim().is_empty() || to_title.trim().is_empty() {
        return Err("关系两端不能为空".into());
    }
    conn.execute(
        "INSERT OR IGNORE INTO memory_relations(scope, owner_id, from_title, to_title, \
         relation_type, source, created) VALUES(?1,?2,?3,?4,?5,?6,?7)",
        params![
            scope,
            owner_id,
            from_title.trim(),
            to_title.trim(),
            relation_type.trim(),
            source,
            now()
        ],
    )
    .map_err(|e| format!("写入关系失败: {e}"))?;
    audit(
        conn,
        "relation_upsert",
        scope,
        owner_id,
        None,
        &format!("{from_title} -> {to_title} ({relation_type})"),
    )
}

pub fn delete_relation(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM memory_relations WHERE id=?1", params![id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn audit(
    conn: &Connection,
    action: &str,
    scope: &str,
    owner_id: &str,
    entry_id: Option<i64>,
    detail: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO memory_audit(action, scope, owner_id, entry_id, detail, created) \
         VALUES(?1,?2,?3,?4,?5,?6)",
        params![action, scope, owner_id, entry_id, detail, now()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_audit(conn: &Connection, limit: i64) -> Result<Vec<AuditRow>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, action, scope, owner_id, entry_id, detail, created FROM memory_audit \
             ORDER BY id DESC LIMIT ?1",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![limit.clamp(1, 500)], |r| {
            Ok(AuditRow {
                id: r.get(0)?,
                action: r.get(1)?,
                scope: r.get(2)?,
                owner_id: r.get(3)?,
                entry_id: r.get(4)?,
                detail: r.get(5)?,
                created: r.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

/// 生命周期:删除会话/项目时级联清空作用域内条目、版本与关系(审计保留)。
pub fn purge_scope(conn: &Connection, scope: &str, owner_id: &str) -> Result<(), String> {
    conn.execute(
        "DELETE FROM memory_entry_versions WHERE entry_id IN \
         (SELECT id FROM memory_entries WHERE scope=?1 AND owner_id=?2)",
        params![scope, owner_id],
    )
    .map_err(|e| e.to_string())?;
    let n = conn
        .execute(
            "DELETE FROM memory_entries WHERE scope=?1 AND owner_id=?2",
            params![scope, owner_id],
        )
        .map_err(|e| e.to_string())?;
    conn.execute(
        "DELETE FROM memory_relations WHERE scope=?1 AND owner_id=?2",
        params![scope, owner_id],
    )
    .map_err(|e| e.to_string())?;
    audit(
        conn,
        "purge_scope",
        scope,
        owner_id,
        None,
        &format!("entries={n}"),
    )
}

/// 统计某会话可见记忆数(会话 + 项目 + 全局),供会话头徽标。
pub fn stats(conn: &Connection, session_id: &str) -> Result<(i64, i64), String> {
    let project_id: Option<String> = conn
        .query_row(
            "SELECT project_id FROM sessions WHERE id=?1",
            params![session_id],
            |r| r.get(0),
        )
        .ok()
        .flatten()
        .filter(|p: &String| !p.is_empty());
    let mut total: i64 = 0;
    let mut candidates: i64 = 0;
    let add = |scope: &str, owner: &str, total: &mut i64, cand: &mut i64| -> Result<(), String> {
        let (t, c): (i64, i64) = conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(status='candidate'),0) FROM memory_entries \
                 WHERE scope=?1 AND owner_id=?2 AND status IN ('active','candidate')",
                params![scope, owner],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| e.to_string())?;
        *total += t;
        *cand += c;
        Ok(())
    };
    add("session", session_id, &mut total, &mut candidates)?;
    if let Some(pid) = project_id.filter(|p| !p.is_empty()) {
        add("project", &pid, &mut total, &mut candidates)?;
    }
    add("global", "", &mut total, &mut candidates)?;
    Ok((total, candidates))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(
            "CREATE TABLE memory_entry_versions (
               id INTEGER PRIMARY KEY AUTOINCREMENT, entry_id INTEGER NOT NULL,
               title TEXT NOT NULL DEFAULT '', content TEXT NOT NULL,
               note TEXT NOT NULL DEFAULT '', created TEXT NOT NULL);
             CREATE TABLE memory_relations (
               id INTEGER PRIMARY KEY AUTOINCREMENT, scope TEXT NOT NULL,
               owner_id TEXT NOT NULL DEFAULT '', from_title TEXT NOT NULL,
               to_title TEXT NOT NULL, relation_type TEXT NOT NULL DEFAULT 'related_to',
               source TEXT NOT NULL DEFAULT 'manual', created TEXT NOT NULL);
             CREATE UNIQUE INDEX idx_mr ON memory_relations(scope, owner_id, from_title, to_title, relation_type);
             CREATE TABLE memory_audit (
               id INTEGER PRIMARY KEY AUTOINCREMENT, action TEXT NOT NULL,
               scope TEXT NOT NULL DEFAULT '', owner_id TEXT NOT NULL DEFAULT '',
               entry_id INTEGER, detail TEXT NOT NULL DEFAULT '', created TEXT NOT NULL);",
        )
        .unwrap();
        c
    }

    #[test]
    fn relations_are_deduplicated() {
        let c = conn();
        // 关系不校验 owner(项目/会话表不在内存库),直接写全局
        upsert_relation(&c, "global", "", "Rust", "tauri", "uses", "manual").unwrap();
        upsert_relation(&c, "global", "", "Rust", "tauri", "uses", "manual").unwrap();
        assert_eq!(
            list_relations(&c, Some("global"), Some("")).unwrap().len(),
            1
        );
    }

    #[test]
    fn audit_records_are_listed_desc() {
        let c = conn();
        audit(&c, "create", "global", "", Some(1), "a").unwrap();
        audit(&c, "delete", "global", "", Some(2), "b").unwrap();
        let rows = list_audit(&c, 10).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].action, "delete");
    }
}
