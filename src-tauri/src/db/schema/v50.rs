//! V50:会话运行模式(Chat / Task)。
//!
//! 模式是能力边界而非偏好:chat 不接触本机(文件 / 命令 / GUI / 子代理),
//! task 放开全量工具。列值为空串表示「未显式选择」,读取时按是否绑定有效
//! 工作区推断(有项目目录 → task,否则 chat),避免旧会话一次性全部落到 chat。

/// 加列;幂等,可安全重复执行。
pub(crate) fn migrate_v50(tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    let has: i64 = tx.query_row(
        "SELECT COUNT(*) FROM pragma_table_info('sessions') WHERE name='mode'",
        [],
        |r| r.get(0),
    )?;
    if has == 0 {
        tx.execute_batch("ALTER TABLE sessions ADD COLUMN mode TEXT NOT NULL DEFAULT '';")?;
    }
    Ok(())
}
