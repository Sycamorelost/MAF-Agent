//! 多 Key 槽位与轮换配置命令。

use crate::db::usage;
use crate::provider::{
    keychain,
    rotation::{self, KeySlotMeta, RotationConfig, RotationState},
    templates,
};

use super::super::templates::notify_providers_changed;
use super::rotation_group;

/// 前端可见的槽位视图(不含明文 Key,仅掩码)。
#[derive(Debug, serde::Serialize)]
pub struct KeySlotView {
    pub slot: u32,
    pub label: String,
    pub enabled: bool,
    /// 权重(>=1)
    pub weight: u32,
    /// 优先级(越大越先使用)
    pub priority: u32,
    /// 掩码(如 sk-a****1234);仅用于展示
    pub masked: Option<String>,
    /// 剩余冷却秒数(0 表示可用)
    pub cooldown_remaining: u64,
}

/// 列出某 Provider 的全部 Key 槽位(含标签 / 启用状态 / 掩码 / 冷却剩余)。
#[tauri::command]
pub fn list_provider_keys(
    state: tauri::State<'_, RotationState>,
    provider_id: String,
) -> Result<Vec<KeySlotView>, String> {
    crate::memory::validate_id(&provider_id)?;
    let cfg = rotation::config_for(&provider_id);
    // 冷却表按编组命名空间存放(同 base_url 组共享),查询时须用同一个 group
    let group = rotation_group(
        &provider_id,
        &templates::find_template(&provider_id)
            .map(|t| t.base_url)
            .unwrap_or_default(),
    );
    let slots = keychain::list_slots(&provider_id)?;
    let out = slots
        .iter()
        .map(|slot| {
            let meta = cfg.keys.iter().find(|k| k.slot == *slot);
            let masked = keychain::load_slot(&provider_id, *slot)
                .ok()
                .flatten()
                .map(|k| usage::mask_key(&k));
            KeySlotView {
                slot: *slot,
                label: meta.map(|m| m.label.clone()).unwrap_or_default(),
                enabled: meta.map(|m| m.enabled).unwrap_or(true),
                weight: meta.map(|m| m.weight).unwrap_or(1).clamp(1, 50),
                priority: meta.map(|m| m.priority).unwrap_or(0),
                masked,
                cooldown_remaining: state.cooldown_remaining(&group, &provider_id, *slot),
            }
        })
        .collect();
    Ok(out)
}

/// 新增 / 覆盖某槽位的 API Key。slot 为 None 时自动分配到下一个空槽位。
/// 返回实际写入的槽位号。
#[tauri::command]
pub fn save_provider_key(
    app: tauri::AppHandle,
    provider_id: String,
    slot: Option<u32>,
    api_key: String,
    label: Option<String>,
) -> Result<u32, String> {
    crate::memory::validate_id(&provider_id)?;
    let key = api_key.trim();
    if key.is_empty() {
        return Err("API Key 不能为空".into());
    }
    let mut map = rotation::load_configs();
    let mut cfg = map.remove(&provider_id).unwrap_or_default();
    let existing = keychain::list_slots(&provider_id)?;
    let s = match slot {
        Some(s) => s,
        None => existing.iter().max().map(|m| m + 1).unwrap_or(0),
    };
    keychain::store_slot(&provider_id, s, key)?;
    let label = label.unwrap_or_default().trim().to_string();
    match cfg.keys.iter_mut().find(|k| k.slot == s) {
        Some(k) => {
            if !label.is_empty() {
                k.label = label;
            }
            k.enabled = true;
        }
        None => cfg.keys.push(KeySlotMeta {
            slot: s,
            label,
            enabled: true,
            weight: 1,
            priority: 0,
        }),
    }
    map.insert(provider_id, cfg);
    rotation::save_configs(&map)?;
    notify_providers_changed(&app);
    Ok(s)
}

/// 更新槽位元数据(标签 / 启用开关 / 权重 / 优先级)。Key 本身不变。
#[tauri::command]
pub fn update_key_slot(
    provider_id: String,
    slot: u32,
    label: String,
    enabled: bool,
    weight: Option<u32>,
    priority: Option<u32>,
) -> Result<(), String> {
    crate::memory::validate_id(&provider_id)?;
    let mut map = rotation::load_configs();
    let mut cfg = map.remove(&provider_id).unwrap_or_default();
    match cfg.keys.iter_mut().find(|k| k.slot == slot) {
        Some(k) => {
            k.label = label.trim().to_string();
            k.enabled = enabled;
            if let Some(w) = weight {
                k.weight = w.clamp(1, 50);
            }
            if let Some(p) = priority {
                k.priority = p;
            }
        }
        None => cfg.keys.push(KeySlotMeta {
            slot,
            label: label.trim().to_string(),
            enabled,
            weight: weight.unwrap_or(1).clamp(1, 50),
            priority: priority.unwrap_or(0),
        }),
    }
    map.insert(provider_id, cfg);
    rotation::save_configs(&map)
}

/// 删除某槽位的 Key 与元数据。
#[tauri::command]
pub fn delete_provider_key(
    app: tauri::AppHandle,
    state: tauri::State<'_, RotationState>,
    provider_id: String,
    slot: u32,
) -> Result<(), String> {
    crate::memory::validate_id(&provider_id)?;
    keychain::delete_slot(&provider_id, slot)?;
    let mut map = rotation::load_configs();
    if let Some(mut cfg) = map.remove(&provider_id) {
        cfg.keys.retain(|k| k.slot != slot);
        map.insert(provider_id.clone(), cfg);
        rotation::save_configs(&map)?;
    }
    state.clear_cooldown(
        &rotation_group(
            &provider_id,
            &templates::find_template(&provider_id)
                .map(|t| t.base_url)
                .unwrap_or_default(),
        ),
        &provider_id,
        slot,
    );
    notify_providers_changed(&app);
    Ok(())
}

/// 读取全部 Provider 的轮换配置(不含任何密钥,可安全下发前端)。
#[tauri::command]
pub fn get_rotation_configs() -> Result<std::collections::HashMap<String, RotationConfig>, String> {
    Ok(rotation::load_configs())
}

/// 保存某 Provider 的轮换开关 / 冷却秒数 / stream_options 支持开关。
/// 槽位元数据(keys)保持不变,避免覆盖标签与顺序。
#[tauri::command]
pub fn set_provider_rotation(
    provider_id: String,
    enabled: bool,
    cooldown_secs: u64,
    supports_stream_options: bool,
) -> Result<(), String> {
    crate::memory::validate_id(&provider_id)?;
    let mut map = rotation::load_configs();
    let mut cfg = map.remove(&provider_id).unwrap_or_default();
    cfg.enabled = enabled;
    cfg.cooldown_secs = cooldown_secs.clamp(1, 3600);
    cfg.supports_stream_options = supports_stream_options;
    map.insert(provider_id, cfg);
    rotation::save_configs(&map)
}
