//! V63:重复任务与依赖(P1-3 / B10)。
//!
//! - `tasks.recurrence`:重复规则 JSON 字符串;NULL/空 = 一次性任务。
//!   结构:`{"freq":"daily|weekday|weekly|monthly|interval","interval_days":N,"last_generated":"..."}`
//! - `tasks.blocked_by`:阻塞任务 id 列表(JSON 数组字符串);NULL/空 = 无依赖。
//!   被阻塞任务在前端禁用"开始"按钮,后端 update 时校验。

fn has_column(tx: &rusqlite::Transaction<'_>, table: &str, col: &str) -> rusqlite::Result<bool> {
    let n: i64 = tx.query_row(
        &format!("SELECT COUNT(*) FROM pragma_table_info('{table}') WHERE name=?1"),
        [col],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// 幂等:可安全重复执行。
pub(crate) fn migrate_v63(tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    if !has_column(tx, "tasks", "recurrence")? {
        tx.execute_batch("ALTER TABLE tasks ADD COLUMN recurrence TEXT;")?;
    }
    if !has_column(tx, "tasks", "blocked_by")? {
        tx.execute_batch("ALTER TABLE tasks ADD COLUMN blocked_by TEXT;")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn adds_recurrence_and_blocked_by_columns_idempotently() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::schema::migrate(&conn).unwrap();
        for col in ["recurrence", "blocked_by"] {
            let n: i64 = conn
                .query_row(
                    &format!("SELECT COUNT(*) FROM pragma_table_info('tasks') WHERE name='{col}'"),
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "缺列 {col}");
        }
        let version: i32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, crate::db::schema::SCHEMA_VERSION);
    }
}
