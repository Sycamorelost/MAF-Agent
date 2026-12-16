//! 命令注册片段：开发工具（Git / 终端 / 设计 / 版本 / 模板 / 技能）。
//!
//! 约定：一条命令占一行（供 `registry::tests` 的快照比对）。
//! 新增命令只改本文件，不碰 `commands/mod.rs`。

define_commands! {
    // M3 PTY 终端(用户交互 shell;Agent shell_exec 不经过这里)
    crate::commands::terminal::shell::terminal_list_shells,
    crate::commands::terminal::shell::terminal_create,
    crate::commands::terminal::shell::terminal_input,
    crate::commands::terminal::shell::terminal_resize,
    crate::commands::terminal::shell::terminal_stop,
    crate::commands::terminal::shell::terminal_list,
    crate::commands::terminal::shell::terminal_replay,
    crate::commands::devworkbench::dev_project_profile,
    crate::commands::devworkbench::dev_project_profile_clear_cache,
    crate::commands::devverify::dev_http_probe,
    // UI 闭环:设计审计 + 隐藏渲染
    crate::commands::design::dev_design_audit,
    crate::commands::design::dev_preview_probe,
    // M5 开发服务器进程监管器(启动/停止/状态/列表)
    crate::commands::devserver::dev_server_start,
    crate::commands::devserver::dev_server_stop,
    crate::commands::devserver::dev_server_status,
    crate::commands::devserver::dev_server_list,
    // 知识库 / 笔记库(迭代 D8)
    crate::commands::notes::notes_list,
    crate::commands::notes::notes_get,
    crate::commands::notes::notes_save,
    crate::commands::notes::notes_delete,
    crate::commands::notes::notes_reimport_presets,
    // Agent 模板(迭代 B2)
    crate::commands::agents::list_agent_templates,
    crate::commands::agents::save_agent_template,
    crate::commands::agents::delete_agent_template,
    crate::commands::agents::restore_builtin_agents,
    crate::commands::agents::export_agent_template,
    crate::commands::agents::export_agent_to_file,
    crate::commands::agents::pick_agent_file,
    crate::commands::agents::import_agent_template,
    crate::commands::agents::set_session_agent,
    crate::commands::agents::apply_agent_prompt,
    // Skills 列表(W2.1)
    crate::commands::skills::list_skills,
    crate::commands::skills::create_skill,
    crate::commands::tutorial::list_tutorials,
    // W4 D-03 Git 面板
    crate::commands::gitpanel::git_status,
    crate::commands::gitpanel::git_diff,
    crate::commands::gitpanel::git_log,
    crate::commands::gitpanel::git_stage,
    crate::commands::gitpanel::git_unstage,
    crate::commands::gitpanel::git_commit,
    crate::commands::gitpanel::git_branch_create,
    crate::commands::gitpanel::git_checkout,
    crate::commands::gitpanel::git_commit_message_suggest,
    crate::commands::gitpanel::git_stash_list,
    crate::commands::gitpanel::git_stash_restore,
    crate::commands::gitpanel::git_blame,
    crate::commands::gitpanel::git_conflicts,
    // W6 D-01 版本历史
    crate::commands::doc_versions::doc_version_settings_get,
    crate::commands::doc_versions::doc_version_settings_save,
    crate::commands::doc_versions::doc_version_snapshot,
    crate::commands::doc_versions::doc_version_list,
    crate::commands::doc_versions::doc_version_read,
    crate::commands::doc_versions::doc_version_diff,
    crate::commands::doc_versions::doc_version_restore,
    crate::commands::doc_versions::doc_version_delete,
    // W6 D-02 模板与周期笔记(周期生成默认关闭)
    crate::commands::note_templates::note_template_list,
    crate::commands::note_templates::note_template_save,
    crate::commands::note_templates::note_template_delete,
    crate::commands::note_templates::note_template_create,
    crate::commands::note_templates::note_template_config_save,
    // P1-2 任务模板:应用 / 从清单保存
    crate::commands::note_templates::task_template_apply,
    crate::commands::note_templates::task_template_save_from_todos,
    // P0 子代理注册表:列出内置角色(设置页可视化)
    crate::commands::subagent_registry::list_subagent_specs,
}
