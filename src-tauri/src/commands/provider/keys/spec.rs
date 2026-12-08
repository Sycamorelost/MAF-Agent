//! Provider 非密钥规格、按槽位组装实例与轮换候选池。

use crate::provider::{
    Provider, keychain,
    openai::OpenAiCompat,
    rotation::{self, KeyCandidate, RotationConfig},
    templates,
};

use crate::commands::provider::assembly::validate_base_url_scheme;

/// Provider 非密钥规格；与 API Key 解耦，便于按槽位组装不同 Key 的实例。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct ChatSpec {
    pub provider_id: String,
    pub model: String,
    pub base_url: String,
    pub display_name: String,
}

/// 从入参解析 Provider 规格(base_url 为空则报错,并做 scheme 安全校验)。
pub(crate) fn resolve_spec(
    provider_id: &str,
    model: &str,
    custom_base_url: Option<&str>,
    custom_display_name: Option<&str>,
) -> Result<ChatSpec, String> {
    let tpl = templates::find_template(provider_id)
        .ok_or_else(|| format!("未知 provider: {}", provider_id))?;
    let base_url = custom_base_url
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| tpl.base_url.clone());
    if base_url.trim().is_empty() {
        return Err(format!("provider {} 未配置 base_url", provider_id));
    }
    validate_base_url_scheme(&base_url)?;
    let display_name = custom_display_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| tpl.display_name.clone());
    Ok(ChatSpec {
        provider_id: tpl.id.clone(),
        model: model.to_string(),
        base_url,
        display_name,
    })
}

/// 用给定 Key 组装 OpenAI 兼容 Provider。
pub(crate) fn build_openai(
    spec: &ChatSpec,
    api_key: &str,
    stream_options: bool,
) -> Box<dyn Provider> {
    Box::new(
        OpenAiCompat::new(
            spec.provider_id.clone(),
            spec.base_url.clone(),
            api_key.to_string(),
        )
        .with_stream_options(stream_options),
    )
}

/// 构造 harness 子调用通道(上下文压缩 / 子智能体委派):取最小槽位的 Key。
/// 无 Key 返回 None —— 子功能降级,主对话流程不受影响(稳定性约束)。
pub(crate) fn build_sub_llm(spec: &ChatSpec) -> Option<crate::provider::SubLlm> {
    let slot = keychain::list_slots(&spec.provider_id)
        .ok()?
        .into_iter()
        .min()?;
    let key = keychain::load_slot(&spec.provider_id, slot).ok()??;
    Some(crate::provider::SubLlm {
        provider: std::sync::Arc::from(build_openai(spec, &key, false)),
        model: spec.model.clone(),
    })
}

/// 计算本次请求可用的槽位顺序(纯函数,便于单测):
///   - 未启用轮换:仅用最小槽位(slot 0),行为与升级前一致;
///   - 启用轮换:按用户配置顺序 + 生效开关过滤,未登记的槽位默认启用并追加。
///
/// 全部被停用时降级为最小槽位,避免彻底不可用。
pub(crate) fn order_slots(existing: &[u32], cfg: &RotationConfig) -> Vec<u32> {
    if existing.is_empty() {
        return Vec::new();
    }
    let min_slot = *existing.iter().min().unwrap_or(&0);
    if !cfg.enabled {
        return vec![min_slot];
    }
    let mut ordered: Vec<u32> = Vec::new();
    for k in cfg.keys.iter().filter(|k| k.enabled) {
        if existing.contains(&k.slot) && !ordered.contains(&k.slot) {
            ordered.push(k.slot);
        }
    }
    for s in existing {
        let disabled = cfg.keys.iter().any(|k| k.slot == *s && !k.enabled);
        if !disabled && !ordered.contains(s) {
            ordered.push(*s);
        }
    }
    if ordered.is_empty() {
        ordered.push(min_slot);
    }
    ordered
}

pub(crate) fn slot_label(cfg: &RotationConfig, slot: u32) -> Option<String> {
    cfg.keys
        .iter()
        .find(|k| k.slot == slot)
        .map(|k| k.label.trim().to_string())
        .filter(|l| !l.is_empty())
}

/// 在 `order_slots` 的次序基础上补上每槽位的权重 / 优先级(未登记 = 权重 1 / 优先级 0)。
fn apply_slot_meta(c: &mut KeyCandidate, cfg: &RotationConfig, slot: u32) {
    if let Some(meta) = cfg.keys.iter().find(|k| k.slot == slot) {
        c.weight = meta.weight.clamp(1, 50);
        c.priority = meta.priority;
    }
}

/// 归一化 base_url(去空白与尾部 '/'、统一小写),用于编组判定。
fn norm_base_url(url: &str) -> String {
    url.trim().trim_end_matches('/').to_ascii_lowercase()
}

/// 轮换状态命名空间:同 base_url 的 Provider 共享一个组(游标 + 冷却表)。
pub(crate) fn rotation_group(provider_id: &str, base_url: &str) -> String {
    let n = norm_base_url(base_url);
    if n.is_empty() {
        provider_id.to_string()
    } else {
        n
    }
}

/// 单 Provider 的候选 Key(按用户配置顺序 + 权重 / 优先级)。
pub(crate) fn own_candidates(provider_id: &str, cfg: &RotationConfig) -> Vec<KeyCandidate> {
    let slots = keychain::list_slots(provider_id).unwrap_or_default();
    order_slots(&slots, cfg)
        .into_iter()
        .map(|slot| {
            let mut c = KeyCandidate::new(provider_id, slot);
            apply_slot_meta(&mut c, cfg, slot);
            c
        })
        .collect()
}

/// 构建本次请求的候选 Key 池。
/// Phase 3 编组:当本 Provider 已启用轮换时,同 base_url 且满足下列条件的**对端 Provider**
/// 的 Key 一并并入候选池(跨 Provider 共享轮换):
///   - 对端自身也启用了轮换(双方 opt-in,避免静默借用他人 Key);
///   - 对端模型列表包含本次请求的模型(模型一致性约束,防止跨窗口模型串用)。
pub(crate) fn key_candidates(
    provider_id: &str,
    base_url: &str,
    model: &str,
    cfg: &RotationConfig,
) -> Vec<KeyCandidate> {
    let mut out = own_candidates(provider_id, cfg);
    if !cfg.enabled {
        return out;
    }
    let group = norm_base_url(base_url);
    if group.is_empty() {
        return out;
    }
    for t in templates::load_all() {
        if t.id == provider_id || norm_base_url(&t.base_url) != group {
            continue;
        }
        if model.is_empty() || !t.models.iter().any(|m| m == model) {
            continue;
        }
        let peer_cfg = rotation::config_for(&t.id);
        if !peer_cfg.enabled {
            continue;
        }
        out.extend(own_candidates(&t.id, &peer_cfg));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rc(enabled: bool, keys: Vec<(u32, bool)>) -> RotationConfig {
        RotationConfig {
            enabled,
            keys: keys
                .into_iter()
                .map(|(slot, en)| crate::provider::rotation::KeySlotMeta {
                    slot,
                    label: format!("k{slot}"),
                    enabled: en,
                    weight: 1,
                    priority: 0,
                })
                .collect(),
            ..Default::default()
        }
    }

    /// 未启用轮换:仅用最小槽位,行为与升级前一致。
    #[test]
    fn order_slots_disabled_uses_min_slot() {
        assert_eq!(order_slots(&[0, 1, 2], &rc(false, vec![])), vec![0]);
        assert_eq!(order_slots(&[1, 2], &rc(false, vec![])), vec![1]);
        assert!(order_slots(&[], &rc(false, vec![])).is_empty());
    }

    /// 启用轮换:按用户配置顺序排列,并跳过被停用的槽位。
    #[test]
    fn order_slots_respects_meta_order_and_enabled() {
        let cfg = rc(true, vec![(2, true), (1, false), (0, true)]);
        assert_eq!(order_slots(&[0, 1, 2], &cfg), vec![2, 0]);
    }

    /// 未登记的槽位默认启用,并追加在已登记槽位之后。
    #[test]
    fn order_slots_appends_unregistered() {
        let cfg = rc(true, vec![(1, true)]);
        assert_eq!(order_slots(&[0, 1, 2], &cfg), vec![1, 0, 2]);
    }

    /// 全部停用时降级为最小槽位,避免彻底不可用。
    #[test]
    fn order_slots_all_disabled_degrades() {
        let cfg = rc(true, vec![(0, false), (1, false)]);
        assert_eq!(order_slots(&[0, 1], &cfg), vec![0]);
    }

    /// Phase 2:权重 / 优先级随配置带入选槽候选(未登记 = weight 1 / priority 0)。
    #[test]
    fn slot_candidates_carry_weight_and_priority() {
        let mut cfg = rc(true, vec![(1, true), (0, true)]);
        cfg.keys[0].weight = 3;
        cfg.keys[0].priority = 2;
        // 次序:登记的 1、0,未登记的 2 追加末尾
        assert_eq!(order_slots(&[0, 1, 2], &cfg), vec![1, 0, 2]);
        let mut c1 = KeyCandidate::new("p", 1);
        apply_slot_meta(&mut c1, &cfg, 1);
        assert_eq!((c1.weight, c1.priority), (3, 2));
        let mut c0 = KeyCandidate::new("p", 0);
        apply_slot_meta(&mut c0, &cfg, 0);
        assert_eq!((c0.weight, c0.priority), (1, 0));
    }

    /// Phase 3:编组命名空间按归一化 base_url 计算(空则回退 provider_id)。
    #[test]
    fn rotation_group_normalizes_base_url() {
        assert_eq!(
            rotation_group("a", " https://Api.Example.com/v1/ "),
            "https://api.example.com/v1"
        );
        assert_eq!(
            rotation_group("a", "https://x.com/"),
            rotation_group("b", "https://X.com")
        );
        assert_eq!(rotation_group("a", ""), "a");
    }
}
