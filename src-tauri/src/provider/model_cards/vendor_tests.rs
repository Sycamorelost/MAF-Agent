//! `vendor` 模块单元测试(从 vendor.rs 拆出)。

use super::super::builtin_cards;
use super::*;

#[test]
fn legacy_string_cache_upgrades_to_fetched_models() {
    let legacy = serde_json::json!({
        "zhipu": ["glm-4.5", "glm-4.6"]
    });
    // 直接验证兼容入口的反序列化形态
    let raw: std::collections::HashMap<String, Vec<CachedEntry>> =
        serde_json::from_value(legacy).unwrap();
    let models: Vec<FetchedModel> = raw
        .get("zhipu")
        .unwrap()
        .iter()
        .map(|e| match e {
            CachedEntry::Id(s) => FetchedModel::id_only(s.clone()),
            CachedEntry::Full(f) => f.as_ref().clone(),
        })
        .collect();
    assert_eq!(models.len(), 2);
    assert_eq!(models[0].id, "glm-4.5");
    assert!(models[0].context_window.is_none());
}

#[test]
fn parse_fetched_captures_metadata_modalities_and_pricing() {
    let json = serde_json::json!({
        "data": [
            {
                "id": "deepseek-flash",
                "name": "DeepSeek-V4.1-Flash",
                "context_window": 1048576,
                "max_output_tokens": 393216,
                "input_modalities": ["text", "image"],
                "output_modalities": ["text"]
            },
            {
                "id": "relay-x",
                "context_length": 128000,
                "max_completion_tokens": 4096,
                "pricing": {"input": 2.5, "output": 9.0, "input_cache_hit": 0.5}
            },
            {"id": "openrouter/owl", "pricing": {"prompt": "0.000003", "completion": "0.000012"}}
        ]
    });
    let models = parse_fetched_models(&json);
    assert_eq!(models.len(), 3);
    let ds = &models[0];
    assert_eq!(ds.id, "deepseek-flash");
    assert_eq!(ds.context_window, Some(1_048_576));
    assert_eq!(ds.max_output, Some(393_216));
    assert!(ds.input_modalities.contains(&"image".to_string()));
    assert!(ds.pricing.is_none());
    let rx = &models[2];
    assert_eq!(rx.id, "relay-x");
    assert_eq!(rx.context_window, Some(128_000));
    let p = rx.pricing.as_ref().unwrap();
    assert_eq!(p.input, Some(2.5));
    assert_eq!(p.output, Some(9.0));
    let or = &models[1];
    let op = or.pricing.as_ref().unwrap();
    // 0.000003 USD/token × 1e6 × 7.15 = 21.45 元/百万
    assert!((op.input.unwrap() - 21.45).abs() < 1e-6);
    assert!(op.note.as_ref().unwrap().contains("OpenRouter"));
}

#[test]
fn vendor_cards_skip_builtin_and_fill_catalog() {
    let builtins = builtin_cards::builtin_model_cards();
    let mut cache = std::collections::HashMap::new();
    cache.insert(
        "deepseek".to_string(),
        vec![
            // 与内置卡重合 → 跳过
            FetchedModel::id_only("deepseek-flash".into()),
            // 厂家新模型,无目录无价格
            FetchedModel::id_only("deepseek-newbie".into()),
        ],
    );
    cache.insert(
        "zhipu".to_string(),
        vec![
            // 仅 id,目录补全价格/上下文
            FetchedModel::id_only("glm-4.6".into()),
            // 厂家自报元数据 + 模态,目录补价
            FetchedModel {
                id: "glm-5.3-flash".into(),
                name: None,
                context_window: None,
                max_output: None,
                input_modalities: vec!["text".into(), "image".into()],
                output_modalities: vec!["text".into()],
                pricing: None,
                reasoning: None,
            },
        ],
    );
    let cards = derive_vendor_cards(&cache, &builtins);
    // 3 张:deepseek-newbie / glm-4.6 / glm-5.3-flash(deepseek-flash 被内置覆盖)
    assert_eq!(cards.len(), 3);
    let newbie = cards
        .iter()
        .find(|c| c.official_model_id == "deepseek-newbie")
        .unwrap();
    assert_eq!(newbie.id, "vendor-deepseek-deepseek-newbie");
    assert!(newbie.pricing.is_none());
    assert_eq!(newbie.cost_tier, "standard");
    let g46 = cards
        .iter()
        .find(|c| c.official_model_id == "glm-4.6")
        .unwrap();
    assert_eq!(g46.context_window, Some(204_800));
    assert_eq!(g46.pricing.as_ref().unwrap().input, Some(3.0));
    assert_eq!(g46.pricing.as_ref().unwrap().output, Some(14.0));
    let flash = cards
        .iter()
        .find(|c| c.official_model_id == "glm-5.3-flash")
        .unwrap();
    assert!(flash.tags.contains(&"vision".to_string()));
    assert_eq!(flash.pricing.as_ref().unwrap().output, Some(2.8));
}

#[test]
fn vendor_pricing_from_api_overrides_catalog() {
    let builtins = builtin_cards::builtin_model_cards();
    let mut cache = std::collections::HashMap::new();
    cache.insert(
        "zhipu".to_string(),
        vec![FetchedModel {
            id: "glm-4.7".into(),
            name: None,
            context_window: Some(999_999),
            max_output: None,
            input_modalities: vec![],
            output_modalities: vec![],
            pricing: Some(ModelPricing {
                input: Some(10.0),
                output: Some(30.0),
                ..Default::default()
            }),
            reasoning: None,
        }],
    );
    let cards = derive_vendor_cards(&cache, &builtins);
    let c = &cards[0];
    // 厂家自报优先
    assert_eq!(c.context_window, Some(999_999));
    assert_eq!(c.pricing.as_ref().unwrap().input, Some(10.0));
}

#[test]
fn merge_fetched_models_preserves_metadata_and_adds_minimal_entries() {
    let existing = vec![
        FetchedModel {
            id: "a".into(),
            name: Some("模型 A".into()),
            context_window: Some(128_000),
            max_output: None,
            input_modalities: vec!["text".into()],
            output_modalities: vec!["text".into()],
            pricing: Some(ModelPricing {
                input: Some(1.0),
                output: Some(2.0),
                ..Default::default()
            }),
            reasoning: Some(crate::provider::reasoning::ReasoningCapability {
                enabled: true,
                can_disable: true,
                levels: true,
            }),
        },
        FetchedModel::id_only("b".into()),
    ];
    // 删除 b、新增 c、保留 a 的元数据;顺序按目标列表
    let merged = merge_fetched_models(&existing, &["a".to_string(), "c".to_string()]);
    assert_eq!(merged.len(), 2);
    assert_eq!(merged[0].id, "a");
    assert_eq!(merged[0].context_window, Some(128_000));
    assert_eq!(merged[0].pricing.as_ref().unwrap().input, Some(1.0));
    assert!(merged[0].reasoning.is_some());
    assert_eq!(merged[1].id, "c");
    assert!(merged[1].context_window.is_none());
    assert!(merged[1].pricing.is_none());
}
