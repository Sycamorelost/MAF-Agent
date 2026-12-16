//! 命令注册片段：模型供应商（模板 / 密钥 / 对话 / 用量）。
//!
//! 约定：一条命令占一行（供 `registry::tests` 的快照比对）。
//! 新增命令只改本文件，不碰 `commands/mod.rs`。

define_commands! {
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
}
