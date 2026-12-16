//! 命令注册片段：桌面状态岛。
//!
//! 约定：一条命令占一行（供 `registry::tests` 的快照比对）。
//! 新增命令只改本文件，不碰 `commands/mod.rs`。

define_commands! {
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
    // 文件阅读器:整份读取(不设字符上限)
    crate::commands::island_transfer::island_pin_open,
}
