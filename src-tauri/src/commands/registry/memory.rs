//! 命令注册片段：记忆（memory.md、统一记忆中心、长期记忆）。
//!
//! 约定：一条命令占一行（供 `registry::tests` 的快照比对）。
//! 新增命令只改本文件，不碰 `commands/mod.rs`。

define_commands! {
    // memory.md
    crate::commands::memory::diff::read_memory,
    crate::commands::memory::diff::write_memory,
    crate::commands::memory::diff::append_memory,
    crate::commands::memory::diff::snapshot_memory,
    crate::commands::memory::diff::list_memory_versions,
    crate::commands::memory::diff::rollback_memory,
    crate::commands::memory::diff::watch_memory,
    crate::commands::memory::diff::unwatch_memory,
    crate::commands::memory::diff::needs_summarize,
    crate::commands::memory::summarize::summarize_memory,
    crate::commands::memory::diff::read_memory_version,
    crate::commands::memory::diff::memory_budget_status,
    // 统一记忆中心
    crate::commands::memory::entries::memory_entries_list,
    crate::commands::memory::entries::memory_entry_create,
    crate::commands::memory::entries::memory_entry_upsert,
    crate::commands::memory::entries::memory_entry_update,
    crate::commands::memory::entries::memory_entry_delete,
    crate::commands::memory::entries::memory_entry_set_status,
    crate::commands::memory::entries::memory_entry_promote,
    crate::commands::memory::entries::memory_entry_versions,
    crate::commands::memory::entries::memory_entry_rollback,
    crate::commands::memory::entries::memory_similar,
    crate::commands::memory::entries::memory_relations_list,
    crate::commands::memory::entries::memory_relation_upsert,
    crate::commands::memory::entries::memory_relation_delete,
    crate::commands::memory::entries::memory_compose,
    crate::commands::memory::entries::memory_stats,
    crate::commands::memory::entries::memory_scope_text,
    crate::commands::memory::entries::memory_render_scope,
    crate::commands::memory::entries::memory_clear_scope,
    crate::commands::memory::entries::memory_audit_list,
    crate::commands::memory::entries::memory_expire_candidates,
    crate::commands::memory::entries::memory_export,
    crate::commands::memory::entries::memory_import,
    crate::commands::memory::entries::memory_settings_get,
    crate::commands::memory::entries::memory_settings_save,
    crate::commands::memory::longterm::mcp_clear_memory,
    crate::commands::memory::longterm::mcp_memory_graph,
}
