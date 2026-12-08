//! V52:会话文件检查点表(N2)。DDL 与 `checkpoints` 模块共用,避免两处漂移。
pub(crate) fn migrate_v52(tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(crate::checkpoints::DDL)
}
