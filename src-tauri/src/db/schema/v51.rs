//! V51:任务总览与阶段(N1 + A1)。
//!
//! - `phase`:Task Mode 内部阶段(planning / executing / verifying;空 = 未启用阶段控制)
//! - `deadline`:截止时间(RFC3339;空 = 无)
//! - `blocked`:阻塞原因(approval / decision / error;空 = 未阻塞)

fn has_column(tx: &rusqlite::Transaction<'_>, table: &str, col: &str) -> rusqlite::Result<bool> {
    let n: i64 = tx.query_row(
        &format!("SELECT COUNT(*) FROM pragma_table_info('{table}') WHERE name=?1"),
        [col],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// 幂等:可安全重复执行。
pub(crate) fn migrate_v51(tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    if !has_column(tx, "tasks", "phase")? {
        tx.execute_batch("ALTER TABLE tasks ADD COLUMN phase TEXT NOT NULL DEFAULT '';")?;
    }
    if !has_column(tx, "tasks", "deadline")? {
        tx.execute_batch("ALTER TABLE tasks ADD COLUMN deadline TEXT;")?;
    }
    if !has_column(tx, "tasks", "blocked")? {
        tx.execute_batch("ALTER TABLE tasks ADD COLUMN blocked TEXT;")?;
    }
    // 总览按会话 + 阶段过滤,补一个轻量索引(不存在时忽略报错)
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_tasks_session ON tasks(session_id, updated);",
    )?;
    Ok(())
}
