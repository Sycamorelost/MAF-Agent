//! 命令注册片段：MCP / GUI 自动化。
//!
//! 约定：一条命令占一行（供 `registry::tests` 的快照比对）。
//! 新增命令只改本文件，不碰 `commands/mod.rs`。

define_commands! {
    // MCP 工具
    crate::commands::mcp::mcp_load_config,
    crate::commands::mcp::get_bootstrap_state,
    crate::commands::mcp::mcp_save_config,
    crate::commands::mcp::mcp_add_server,
    crate::commands::mcp::mcp_remove_server,
    crate::commands::mcp::mcp_start_server,
    crate::commands::mcp::mcp_start_all_enabled,
    crate::commands::mcp::mcp_list_tools,
    crate::commands::mcp::mcp_call_tool_with_approval,
    crate::commands::mcp::mcp_resolve_approval,
    crate::commands::mcp::mcp_clear_session_allowed,
    crate::commands::mcp::mcp_collect_tools,
    // W2.2 工具指纹;W2.3 二进制登记/npx 锁定
    crate::commands::mcp::mcp_tool_watch,
    crate::commands::mcp::mcp_binary_registry,
    crate::commands::mcp::mcp_scan_binaries,
    crate::commands::mcp::mcp_pin_npx,
    // P4:工具调用记录全文(按 id 按需加载)
    crate::commands::mcp::mcp_get_tool_log,
    crate::commands::mcp::mcp_get_approval_policy,
    crate::commands::mcp::mcp_set_approval_policy,
    // mcp_doctor 诊断
    crate::commands::mcp_diagnosis::mcp_doctor,
    // P2:GUI 自动化策略与自检
    crate::commands::gui::gui_get_policy,
    crate::commands::gui::gui_save_policy,
    crate::commands::gui::gui_list_windows,
    crate::commands::gui::gui_find_elements,
}
