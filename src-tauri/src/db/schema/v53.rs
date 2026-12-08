//! V53:桌面状态岛(S5)——文件中转表 island_stash 与快捷方式表 island_pins。
//!
//! DDL 与 `commands::island` 共用同一常量,避免两处漂移。
pub(crate) fn migrate_v53(tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(crate::commands::island::DDL)
}
