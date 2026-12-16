//! 命令注册片段：会话 / 消息 / 分支 / 归档。
//!
//! 约定：一条命令占一行（供 `registry::tests` 的快照比对）。
//! 新增命令只改本文件，不碰 `commands/mod.rs`。

define_commands! {
    // session
    crate::commands::memory::crud::create_session,
    crate::commands::memory::crud::list_sessions,
    crate::commands::memory::crud::get_session,
    crate::commands::memory::crud::session_get_todos,
    crate::commands::memory::todos::todo_append,
    crate::commands::memory::crud::rename_session,
    crate::commands::memory::crud::clone_session,
    crate::commands::memory::crud::session_export_file,
    crate::commands::memory::crud::set_session_model,
    crate::commands::memory::crud::delete_session,
    crate::commands::memory::crud::delete_session_if_empty,
    crate::commands::memory::crud::prune_empty_sessions,
    // 归档与批量操作(V41)
    crate::commands::memory::archive::list_archived_sessions,
    crate::commands::memory::archive::set_session_archived,
    crate::commands::memory::archive::set_sessions_archived,
    crate::commands::memory::archive::set_sessions_project,
    crate::commands::memory::archive::delete_sessions,
    crate::commands::memory::crud::update_session_settings,
    crate::commands::memory::crud::set_session_web_search,
    crate::commands::memory::crud::set_session_workbench_mode,
    crate::commands::memory::crud::set_session_permission_mode,
    crate::commands::memory::crud::set_session_mode,
    // P1-5 / B12:会话组织——置顶 + 标签
    crate::commands::memory::crud::set_session_pinned,
    crate::commands::memory::crud::set_session_tags,
    // message
    crate::commands::memory::crud::append_message,
    crate::commands::memory::crud::list_messages,
    crate::commands::memory::crud::list_messages_page,
    crate::commands::memory::crud::clear_messages,
    crate::commands::memory::crud::delete_message,
    crate::commands::memory::crud::delete_messages_from,
    crate::commands::memory::crud::update_message,
    // 会话分支树(B6 / F4)
    crate::commands::memory::crud::list_branches,
    crate::commands::memory::crud::fork_branch,
    crate::commands::memory::crud::set_active_branch,
    crate::commands::memory::crud::rename_branch,
    crate::commands::memory::crud::delete_branch,
    // 迭代 D3
    crate::commands::memory::crud::set_session_memory_strategy,
}
