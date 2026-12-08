//! API Key 槽位 / 轮换配置命令,以及 Provider 规格组装辅助。

use crate::provider::{keychain, templates};

use super::templates::notify_providers_changed;

mod slots;
mod spec;

pub use slots::*;

pub(crate) use spec::*;

/// 保存某 Provider 的 API Key(加密落盘)。
#[tauri::command]
pub fn save_api_key(
    app: tauri::AppHandle,
    provider_id: String,
    api_key: String,
) -> Result<(), String> {
    // 与 save_provider_key 口径一致:trim 后拒绝空值,避免「已配置但必失败」的误导状态(FUNC-2 修复)
    let key = api_key.trim();
    if key.is_empty() {
        return Err("API Key 不能为空".into());
    }
    keychain::store(&provider_id, key)?;
    notify_providers_changed(&app);
    Ok(())
}

/// 删除某 Provider 的 API Key。
#[tauri::command]
pub fn delete_api_key(app: tauri::AppHandle, provider_id: String) -> Result<(), String> {
    keychain::remove(&provider_id)?;
    notify_providers_changed(&app);
    Ok(())
}

/// 列出已存 API Key 的 provider_id 列表。
#[tauri::command]
pub fn list_stored_provider_ids() -> Result<Vec<String>, String> {
    keychain::list_stored()
}

/// 检测某 Provider 是否已配 Key(多槽位:任一槽位有 Key 即为已配置)。
#[tauri::command]
pub fn has_api_key(provider_id: String) -> Result<bool, String> {
    Ok(!keychain::list_slots(&provider_id)?.is_empty())
}
