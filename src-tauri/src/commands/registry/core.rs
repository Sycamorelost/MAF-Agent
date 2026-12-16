//! 命令注册片段：设置 / 数据目录 / 需求决策 / 交付产物。
//!
//! 约定：一条命令占一行（供 `registry::tests` 的快照比对）。
//! 新增命令只改本文件，不碰 `commands/mod.rs`。

define_commands! {
    // 产物(交付卡)
    crate::commands::deliverable::list_deliverables,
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
}
