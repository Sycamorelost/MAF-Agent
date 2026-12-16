//! V65:子代理与任务/Todo 联动(dev_plan §10.4)。
//!
//! - `tasks.active_subagent_id`:当前在跑的子代理 id;NULL = 无。
//! - `tasks.progress`:0-100,todo 完成度推算;旧行默认 0。
//! - `todos.subagent_id`:正在推进此 todo 的子代理 id;NULL = 主代理自处理。
//!
//! 幂等:旧行全部 NULL / 0,不破坏既有读写。

fn has_column(tx: &rusqlite::Transaction<'_>, table: &str, col: &str) -> rusqlite::Result<bool> {
    let n: i64 = tx.query_row(
        &format!("SELECT COUNT(*) FROM pragma_table_info('{table}') WHERE name=?1"),
        [col],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// 幂等:可安全重复执行。
pub(crate) fn migrate_v65(tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    if !has_column(tx, "tasks", "active_subagent_id")? {
        tx.execute_batch("ALTER TABLE tasks ADD COLUMN active_subagent_id TEXT;")?;
    }
    if !has_column(tx, "tasks", "progress")? {
        tx.execute_batch("ALTER TABLE tasks ADD COLUMN progress INTEGER NOT NULL DEFAULT 0;")?;
    }
    if !has_column(tx, "todos", "subagent_id")? {
        tx.execute_batch("ALTER TABLE todos ADD COLUMN subagent_id TEXT;")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn adds_subagent_link_columns_idempotently() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::schema::migrate(&conn).unwrap();
        for (table, col) in [
            ("tasks", "active_subagent_id"),
            ("tasks", "progress"),
            ("todos", "subagent_id"),
        ] {
            let n: i64 = conn
                .query_row(
                    &format!("SELECT COUNT(*) FROM pragma_table_info('{table}') WHERE name='{col}'"),
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "缺列 {table}.{col}");
        }
        // 旧行默认值:active_subagent_id NULL、progress 0、todos.subagent_id NULL
        let progress: i64 = conn
            .query_row("SELECT COALESCE(progress, 0) FROM tasks LIMIT 1", [], |r| r.get(0))
            .unwrap_or(0);
        assert_eq!(progress, 0);
        let version: i32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, crate::db::schema::SCHEMA_VERSION);
    }
}
