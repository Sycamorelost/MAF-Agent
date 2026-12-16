//! V62:任务截止提醒(P0-2 / B5)。
//!
//! - `tasks.reminded_at`:已发送过截止提醒的 RFC3339 时间;NULL = 未提醒。
//!   配合调度 tick 扫描,确保同一任务只提醒一次,重启不重复轰炸。

fn has_column(tx: &rusqlite::Transaction<'_>, table: &str, col: &str) -> rusqlite::Result<bool> {
    let n: i64 = tx.query_row(
        &format!("SELECT COUNT(*) FROM pragma_table_info('{table}') WHERE name=?1"),
        [col],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// 幂等:可安全重复执行。
pub(crate) fn migrate_v62(tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    if !has_column(tx, "tasks", "reminded_at")? {
        tx.execute_batch("ALTER TABLE tasks ADD COLUMN reminded_at TEXT;")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn adds_reminded_at_column_idempotently() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::schema::migrate(&conn).unwrap();
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('tasks') WHERE name='reminded_at'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1);
        let version: i32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, crate::db::schema::SCHEMA_VERSION);
    }
}
