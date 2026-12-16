//! 命令注册片段：系统能力（文件 / 备份 / 搜索 / 托盘 / 小窗 / 诊断）。
//!
//! 约定：一条命令占一行（供 `registry::tests` 的快照比对）。
//! 新增命令只改本文件，不碰 `commands/mod.rs`。

define_commands! {
    // 诊断:静默失败计数(P2,只读)
    crate::commands::diagnostics::diagnostics_failure_counts,
    crate::commands::diagnostics::diagnostics_create_bundle,
    // 联网搜索(P0 自 research 迁出,IPC 名不变)
    crate::commands::websearch::get_search_config,
    crate::commands::websearch::save_search_config,
    crate::commands::websearch::search_test,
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
    crate::commands::docfile::doc_read_text,
    // 窗口行为:最大化 / 还原(关闭 Aero Snap 后仍需保留按钮能力)
    crate::commands::snap_guard::toggle_main_maximize,
    // 托盘自定义菜单动作(显示主窗 / 小窗 / 收起 / 退出)
    crate::commands::tray::tray_menu_action,
    crate::commands::tray::tray_menu_fit,
    // 文件服务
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
    crate::commands::fs::fs_open,
    crate::commands::fs::fs_reveal,
    crate::commands::fs::fs_read_data_url,
    // W2.5 可选字段加密(默认关闭)
    crate::commands::crypto::encryption_settings_get,
    crate::commands::crypto::encryption_settings_save,
}
