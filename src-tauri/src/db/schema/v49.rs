//! V49:统一记忆条目。
//!
//! 记忆从「每会话一份 memory.md / 项目一段 shared_context / MCP 一份 JSONL」的三套孤岛，
//! 收敛为一张结构化条目表：
//!   - scope = global / project / session，owner_id 指向具体归属；
//!   - 每条记忆有 kind / source / status / pinned / dedupe_key，可条目级编辑、锁定、追溯；
//!   - memory.md 退化为「渲染副本」，仍然参与注入与外部编辑，但事实源是基表。
//!
//! 同时保留条目级版本、关系边与审计，供记忆中心可视化与回滚。

/// 建表 + 索引;幂等,可安全重复执行。
pub(crate) fn migrate_v49(tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS memory_entries (
           id             INTEGER PRIMARY KEY AUTOINCREMENT,
           scope          TEXT NOT NULL,
           owner_id       TEXT NOT NULL DEFAULT '',
           kind           TEXT NOT NULL DEFAULT 'fact',
           title          TEXT NOT NULL DEFAULT '',
           content        TEXT NOT NULL,
           source         TEXT NOT NULL DEFAULT 'manual',
           status         TEXT NOT NULL DEFAULT 'active',
           pinned         INTEGER NOT NULL DEFAULT 0,
           confidence     REAL NOT NULL DEFAULT 1.0,
           dedupe_key     TEXT NOT NULL DEFAULT '',
           source_session TEXT,
           source_msg_id  INTEGER,
           created        TEXT NOT NULL,
           updated        TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_memory_entries_scope
           ON memory_entries(scope, owner_id, status, id);
         CREATE INDEX IF NOT EXISTS idx_memory_entries_dedupe
           ON memory_entries(scope, owner_id, dedupe_key);
         CREATE INDEX IF NOT EXISTS idx_memory_entries_source
           ON memory_entries(source_session, id);

         CREATE TABLE IF NOT EXISTS memory_relations (
           id            INTEGER PRIMARY KEY AUTOINCREMENT,
           scope         TEXT NOT NULL,
           owner_id      TEXT NOT NULL DEFAULT '',
           from_title    TEXT NOT NULL,
           to_title      TEXT NOT NULL,
           relation_type TEXT NOT NULL DEFAULT 'related_to',
           source        TEXT NOT NULL DEFAULT 'manual',
           created       TEXT NOT NULL
         );
         CREATE UNIQUE INDEX IF NOT EXISTS idx_memory_relations_unique
           ON memory_relations(scope, owner_id, from_title, to_title, relation_type);

         CREATE TABLE IF NOT EXISTS memory_entry_versions (
           id       INTEGER PRIMARY KEY AUTOINCREMENT,
           entry_id INTEGER NOT NULL,
           title    TEXT NOT NULL DEFAULT '',
           content  TEXT NOT NULL,
           note     TEXT NOT NULL DEFAULT '',
           created  TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_memory_entry_versions
           ON memory_entry_versions(entry_id, id);

         CREATE TABLE IF NOT EXISTS memory_audit (
           id         INTEGER PRIMARY KEY AUTOINCREMENT,
           action     TEXT NOT NULL,
           scope      TEXT NOT NULL DEFAULT '',
           owner_id   TEXT NOT NULL DEFAULT '',
           entry_id   INTEGER,
           detail     TEXT NOT NULL DEFAULT '',
           created    TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_memory_audit_created
           ON memory_audit(created, id);",
    )
}
