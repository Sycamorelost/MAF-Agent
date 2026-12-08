//! V48:决策卡的二级边界 —— 分支。
//!
//! 决策原本只按会话隔离(`decisions.session_id`),但同一会话存在分支时间线。
//! 用户心智里「分支 = 独立对话」,因此决策卡与摘要也必须随分支隔离:
//! 分支 A 的待决策不会出现在分支 B,提交/取消仍以会话为硬边界。
//! `branch_id` 默认 `main`,旧记录自动归入主分支。

/// 加列 + 索引;幂等,可安全重复执行。
pub(crate) fn migrate_v48(tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    let has_col: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('decisions') WHERE name='branch_id'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if has_col == 0 {
        tx.execute_batch(
            "ALTER TABLE decisions ADD COLUMN branch_id TEXT NOT NULL DEFAULT 'main';",
        )?;
    }
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_decisions_branch
           ON decisions(session_id, branch_id, status);",
    )?;
    Ok(())
}
