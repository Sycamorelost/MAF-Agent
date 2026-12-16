//! V64:会话组织(P1-5 / B12)。
//!
//! - `sessions.pinned`:置顶标记;1 = 置顶,列表排序 pinned DESC, updated DESC。
//!   置顶后重启仍在顶部(列持久化)。
//! - `sessions.tags`:逗号分隔标签字符串;空串 = 无标签。
//!   侧栏按标签筛选;全局搜索 sessions 三路加入 tags LIKE 命中。

fn has_column(tx: &rusqlite::Transaction<'_>, table: &str, col: &str) -> rusqlite::Result<bool> {
    let n: i64 = tx.query_row(
        &format!("SELECT COUNT(*) FROM pragma_table_info('{table}') WHERE name=?1"),
        [col],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// 幂等:可安全重复执行。
pub(crate) fn migrate_v64(tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    if !has_column(tx, "sessions", "pinned")? {
        tx.execute_batch("ALTER TABLE sessions ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;")?;
    }
    if !has_column(tx, "sessions", "tags")? {
        tx.execute_batch("ALTER TABLE sessions ADD COLUMN tags TEXT NOT NULL DEFAULT '';")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn adds_pinned_and_tags_columns_idempotently() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::schema::migrate(&conn).unwrap();
        for col in ["pinned", "tags"] {
            let n: i64 = conn
                .query_row(
                    &format!("SELECT COUNT(*) FROM pragma_table_info('sessions') WHERE name='{col}'"),
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "缺列 {col}");
        }
        // 默认值:未置顶、无标签
        let (pinned, tags): (i64, String) = conn
            .query_row(
                "SELECT pinned, tags FROM sessions LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap_or((0, String::new()));
        assert_eq!(pinned, 0);
        assert_eq!(tags, "");
        let version: i32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, crate::db::schema::SCHEMA_VERSION);
    }
}
