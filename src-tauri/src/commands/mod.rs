//! Tauri commands 集合。

pub mod agents;
pub mod attachment;
pub mod attachment_center;
pub mod attachment_quota;
pub mod attachment_rejects;
pub mod checkpoints;
pub mod datadir;
pub mod decision;
pub mod deliverable;
pub mod design;
pub mod devserver;
pub mod devverify;
pub mod devworkbench;
pub mod diagnostics;
pub mod doc;
pub mod docfile;
pub mod export;
pub mod fs;
pub mod gui;
pub mod impact;
pub mod island;
pub mod island_actions;
pub mod island_drag;
pub mod island_files;
pub mod island_popup;
pub mod island_store;
pub mod island_transfer;
pub mod island_window;
pub mod mcp;
pub mod mcp_diagnosis;
pub mod memory;
pub mod notes;
pub mod popout;
pub mod preview_binary;
pub mod preview_office;
pub mod preview_source;
pub mod preview_zip;
pub mod projects;
pub mod provider;
pub mod review;
pub mod rules;
pub mod search;
pub mod search_attachments;
pub mod settings;
pub mod snap_guard;
pub mod task_board;
pub mod tasks;
pub mod terminal;
pub mod tray;
pub mod tutorial;
pub mod websearch;
/// 汇总所有 command handler,供 Builder.invoke_handler 注册。
///
/// 用法:`tauri::Builder::default().invoke_handler(commands::all())`
macro_rules! all_commands {
    () => {
        tauri::generate_handler![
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
            // message
            crate::commands::memory::crud::append_message,
            crate::commands::memory::crud::list_messages,
            crate::commands::memory::crud::list_messages_page,
            crate::commands::memory::crud::clear_messages,
            crate::commands::memory::crud::delete_message,
            crate::commands::memory::crud::delete_messages_from,
            crate::commands::memory::crud::update_message,
            // 产物(交付卡)
            crate::commands::deliverable::list_deliverables,
            // 会话分支树(B6 / F4)
            crate::commands::memory::crud::list_branches,
            crate::commands::memory::crud::fork_branch,
            crate::commands::memory::crud::set_active_branch,
            crate::commands::memory::crud::rename_branch,
            crate::commands::memory::crud::delete_branch,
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
            // 迭代 D3
            crate::commands::memory::crud::set_session_memory_strategy,
            crate::commands::memory::diff::read_memory_version,
            crate::commands::memory::diff::memory_budget_status,
            // 统一记忆中心(M0–M7):条目 CRUD / 候选 / 关系 / 版本 / 注入 / 导入导出 / 设置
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
            crate::commands::settings::get_settings,
            crate::commands::settings::save_settings,
            // 会话需求决策(M5):待处理 / 提交 / 自动决策 / 取消 / 偏好
            crate::commands::decision::decision_pending,
            crate::commands::decision::decision_recent,
            crate::commands::decision::decision_submit,
            crate::commands::decision::decision_auto,
            crate::commands::decision::decision_cancel,
            crate::commands::decision::decision_get_policy,
            crate::commands::decision::decision_set_policy,
            // 数据目录(可自定义)
            crate::commands::datadir::get_data_dir,
            crate::commands::datadir::pick_data_dir,
            crate::commands::datadir::set_data_dir,
            crate::commands::datadir::open_data_dir,
            crate::commands::datadir::restart_app,
            // attachment(迭代 D1 / F7 附件中心);命令注册使用子模块原始路径。
            crate::commands::attachment::save::save_attachment,
            crate::commands::attachment::save::save_attachment_from_path,
            crate::commands::attachment::save::extract_text_preview,
            crate::commands::attachment::save::read_attachment_data,
            crate::commands::attachment::save::preview_get_asset_info,
            crate::commands::attachment::save::preview_get_asset_info_by_path,
            crate::commands::attachment::save::preview_read_attachment_text,
            // M2 Office 结构化预览(docx/xlsx/pptx)
            crate::commands::preview_office::preview_read_office,
            // 统一 ZIP 预览(附件/产物/工作区)
            crate::commands::preview_zip::preview_read_zip,
            // 统一二进制预览(附件/产物/工作区)
            crate::commands::preview_binary::preview_read_binary,
            crate::commands::attachment::center::list_all_attachments,
            crate::commands::attachment::center::insert_attachment_to_session,
            crate::commands::attachment::center::delete_attachment,
            // 会话级文档清单 + 附件中心导入(复用已解析块,不重新提取)
            crate::commands::attachment::center::list_session_docs,
            crate::commands::attachment::center::import_attachment_from_center,
            crate::commands::attachment::center::copy_attachment_from_center,
            // 附件中心增强(F7.1):批量清理 / 失败重试 / 拒绝原因留存
            crate::commands::attachment_center::delete_attachments_batch,
            crate::commands::attachment_center::retry_attachment_extract,
            crate::commands::attachment_rejects::record_attachment_rejects,
            crate::commands::attachment_rejects::list_attachment_rejects,
            crate::commands::attachment_rejects::clear_attachment_rejects,
            // 文档预检索(R4:发送前本地检索,不依赖模型主动调工具)
            crate::commands::doc::doc_prefetch,
            // provider
            crate::commands::provider::templates::list_provider_templates,
            crate::commands::provider::keys::save_api_key,
            crate::commands::provider::keys::delete_api_key,
            crate::commands::provider::keys::list_stored_provider_ids,
            crate::commands::provider::keys::has_api_key,
            crate::commands::provider::templates::save_provider_template,
            crate::commands::provider::templates::set_provider_models,
            crate::commands::provider::templates::delete_provider_template,
            crate::commands::provider::templates::restore_builtin_templates,
            crate::commands::provider::chat::command::chat_start_run,
            crate::commands::provider::chat::run::state::chat_run_state,
            crate::commands::provider::run_metrics::list_run_metrics,
            crate::commands::provider::run_metrics::export_run_metrics,
            crate::commands::provider::stream::cancel_stream,
            crate::commands::provider::models::fetch_provider_models,
            crate::commands::provider::models::list_model_cards,
            crate::commands::provider::models::save_model_card,
            crate::commands::provider::models::get_provider_model_config,
            crate::commands::provider::models::save_provider_model_config,
            // 思考能力(v1.9.0 工作块 I)
            crate::commands::provider::models::get_reasoning_capability,
            crate::commands::provider::models::get_reasoning_override,
            crate::commands::provider::models::save_reasoning_override,
            // API 流转:多 Key 槽位 + 轮换配置 + 用量统计
            crate::commands::provider::keys::list_provider_keys,
            crate::commands::provider::keys::save_provider_key,
            crate::commands::provider::keys::update_key_slot,
            crate::commands::provider::keys::delete_provider_key,
            crate::commands::provider::keys::get_rotation_configs,
            crate::commands::provider::keys::set_provider_rotation,
            crate::commands::provider::usage::usage_summary,
            crate::commands::provider::usage::usage_entries,
            crate::commands::provider::usage::usage_key_health,
            crate::commands::provider::usage::usage_hourly,
            crate::commands::provider::usage::session_usage_stats,
            crate::commands::provider::usage::usage_recalc,
            // 用量明细导出为格式化 Excel(全量,不截断)
            crate::commands::provider::usage_export::export_usage_entries_xlsx,
            // 项目(P8.1 项目化升级)
            crate::commands::projects::project_list,
            crate::commands::projects::project_list_archived,
            crate::commands::projects::project_set_archived,
            crate::commands::projects::project_create,
            crate::commands::projects::project_rename,
            crate::commands::projects::project_update_path,
            crate::commands::projects::project_update_model,
            crate::commands::projects::project_update_context,
            crate::commands::projects::project_delete,
            crate::commands::projects::project_update_sort,
            crate::commands::projects::session_set_project,
            // 诊断:静默失败计数(P2,只读)
            crate::commands::diagnostics::diagnostics_failure_counts,
            // 联网搜索(P0 自 research 迁出,IPC 名不变)
            crate::commands::websearch::get_search_config,
            crate::commands::websearch::save_search_config,
            crate::commands::websearch::search_test,
            // 工作台任务计划(harness 目标级任务)
            crate::commands::tasks::task_create,
            crate::commands::tasks::task_list,
            crate::commands::tasks::task_update,
            crate::commands::tasks::task_set_plan,
            crate::commands::tasks::task_delete,
            // N5:项目规则来源(会话头徽标)
            crate::commands::rules::rules_inspect,
            // N1:跨会话任务总览
            crate::commands::task_board::task_board_list,
            // N2:会话文件检查点
            crate::commands::checkpoints::checkpoint_create,
            crate::commands::checkpoints::checkpoint_list,
            crate::commands::checkpoints::checkpoint_restore,
            crate::commands::checkpoints::checkpoint_restore_to_message,
            crate::commands::checkpoints::checkpoint_delete,
            // N4:评审与诊断
            crate::commands::review::review_summary,
            crate::commands::review::review_export,
            // N3:影响面分析(检查器验证卡)
            crate::commands::impact::impact_analyze,
            // 通用导出(另存为令牌 / 打印导出 PDF)
            crate::commands::export::pick_save_path,
            crate::commands::export::export_pdf,
            // 文件阅读器:原生打开文件(md / txt)
            crate::commands::export::pick_doc_file,
            // 全局搜索
            crate::commands::search::search_all,
            // 小窗 Popout
            crate::commands::popout::toggle_popout,
            crate::commands::popout::popout_open_state,
            crate::commands::popout::set_popout_alpha,
            // 桌面状态岛(S5):横条窗口 + 中转 / 快捷方式
            crate::commands::island::toggle_island,
            crate::commands::island::island_state,
            crate::commands::island::island_stats,
            crate::commands::island_window::island_dock,
            crate::commands::island_window::island_capture,
            crate::commands::island_popup::island_popup_show,
            crate::commands::island_popup::island_popup_hide,
            crate::commands::island_popup::island_popup_toggle,
            crate::commands::island_popup::island_popup_hold,
            crate::commands::island_popup::island_popup_fit,
            crate::commands::island_files::island_pick_files,
            crate::commands::island_files::island_drop_paths,
            crate::commands::island_transfer::island_stash_clear,
            crate::commands::island_transfer::island_stash_remove,
            crate::commands::island_transfer::island_stash_open,
            crate::commands::island_transfer::island_stash_reveal,
            crate::commands::island_transfer::island_stash_reveal_source,
            crate::commands::island_transfer::island_stash_export,
            crate::commands::island_transfer::island_stash_eject,
            crate::commands::island_transfer::island_stash_drag,
            crate::commands::island_transfer::island_open_stash_dir,
            crate::commands::island_actions::island_actions,
            crate::commands::island_actions::island_open_session,
            crate::commands::island_actions::island_open_settings,
            crate::commands::island::island_stash_list,
            crate::commands::island::island_pins_list,
            crate::commands::island::island_pins_add,
            crate::commands::island::island_pins_remove,
            crate::commands::island::island_pins_reorder,
            crate::commands::island_transfer::island_pin_open,
            // 文件阅读器:整份读取(不设字符上限)
            crate::commands::docfile::doc_read_text,
            // 窗口行为:最大化 / 还原(关闭 Aero Snap 后仍需保留按钮能力)
            crate::commands::snap_guard::toggle_main_maximize,
            // 托盘自定义菜单动作(显示主窗 / 小窗 / 收起 / 退出)
            crate::commands::tray::tray_menu_action,
            crate::commands::tray::tray_menu_fit,
            // M3 PTY 终端(用户交互 shell;Agent shell_exec 不经过这里)
            crate::commands::terminal::shell::terminal_list_shells,
            crate::commands::terminal::shell::terminal_create,
            crate::commands::terminal::shell::terminal_input,
            crate::commands::terminal::shell::terminal_resize,
            crate::commands::terminal::shell::terminal_stop,
            crate::commands::terminal::shell::terminal_list,
            crate::commands::terminal::shell::terminal_replay,
            // M4 项目画像(只读探测,无网络无执行)
            crate::commands::devworkbench::dev_project_profile,
            crate::commands::devworkbench::dev_project_profile_clear_cache,
            // M5 本机 HTTP 健康探测(仅回环地址)
            crate::commands::devverify::dev_http_probe,
            // UI 闭环:静态设计审计 + 隐藏 WebView 渲染采集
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
            // 教程卡(迭代 D7.2)
            crate::commands::tutorial::list_tutorials,
            // MCP 工具(Phase 4:配置管理 + 内置时间;Phase 5:运行时 + HITL 审批)
            crate::commands::mcp::mcp_load_config,
            crate::commands::mcp::get_bootstrap_state,
            crate::commands::mcp::mcp_save_config,
            crate::commands::memory::longterm::mcp_clear_memory,
            crate::commands::memory::longterm::mcp_memory_graph,
            crate::commands::mcp::mcp_add_server,
            crate::commands::mcp::mcp_remove_server,
            crate::commands::mcp::mcp_start_server,
            crate::commands::mcp::mcp_start_all_enabled,
            crate::commands::mcp::mcp_list_tools,
            crate::commands::mcp::mcp_call_tool_with_approval,
            crate::commands::mcp::mcp_resolve_approval,
            crate::commands::mcp::mcp_clear_session_allowed,
            crate::commands::mcp::mcp_collect_tools,
            // P4:工具调用记录全文(按 id 按需加载)
            crate::commands::mcp::mcp_get_tool_log,
            crate::commands::mcp::mcp_get_approval_policy,
            crate::commands::mcp::mcp_set_approval_policy,
            // C2:P0a 稳定性保底 —— mcp_doctor 诊断命令(二进制存在/版本/能否启动/失败原因)
            crate::commands::mcp_diagnosis::mcp_doctor,
            // P2:GUI 自动化策略与自检
            crate::commands::gui::gui_get_policy,
            crate::commands::gui::gui_save_policy,
            crate::commands::gui::gui_list_windows,
            crate::commands::gui::gui_find_elements,
            // 文件服务(无沙箱 + 备份回滚 + 办公格式导出)
            crate::commands::fs::fs_workspace_info,
            crate::commands::fs::fs_list,
            crate::commands::fs::fs_read_text,
            crate::commands::fs::fs_read_snapshot,
            crate::commands::fs::fs_write_text,
            crate::commands::fs::fs_delete,
            crate::commands::fs::fs_backup_list,
            crate::commands::fs::fs_backup_read,
            crate::commands::fs::fs_restore,
            crate::commands::fs::fs_open_workspace,
            crate::commands::fs::fs_pick_workspace_dir,
            crate::commands::fs::fs_open_backups,
            crate::commands::fs::fs_open,
            crate::commands::fs::fs_reveal,
            crate::commands::fs::fs_read_data_url,
        ]
    };
}

pub(crate) use all_commands;
