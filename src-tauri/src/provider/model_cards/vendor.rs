use serde::{Deserialize, Serialize};

use super::catalog::vendor_catalog;
use super::user::USD_TO_CNY;
use super::{ModelCard, ModelPricing};

// ---------- 厂家模型拉取:元数据缓存 + 价格补全 ----------

/// 厂家 `/models` 单个模型随拉取一起带回的元数据。
/// 多数厂家只给 id;DeepSeek 等会给上下文/输出上限/模态;价格字段仅部分中转站提供。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchedModel {
    /// 官方 model id(请求传参值)
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub context_window: Option<u64>,
    #[serde(default)]
    pub max_output: Option<u64>,
    #[serde(default)]
    pub input_modalities: Vec<String>,
    #[serde(default)]
    pub output_modalities: Vec<String>,
    /// 厂家自报价格(无则由内置刊例目录/用户手填补齐)
    #[serde(default)]
    pub pricing: Option<ModelPricing>,
    /// 思考能力声明(v1.9.0 工作块 I;仅由模型卡手动修正写入,厂家 /models 不返回该字段。
    /// 缺省 None = 走内置规则表推断,见 provider/reasoning.rs)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<crate::provider::reasoning::ReasoningCapability>,
}

impl FetchedModel {
    fn id_only(id: String) -> Self {
        Self {
            id,
            name: None,
            context_window: None,
            max_output: None,
            input_modalities: Vec::new(),
            output_modalities: Vec::new(),
            pricing: None,
            reasoning: None,
        }
    }
}

/// 旧缓存(`Vec<String>`,仅 id)与新缓存(`Vec<FetchedModel>`)的兼容反序列化形态。
#[derive(Deserialize)]
#[serde(untagged)]
enum CachedEntry {
    Id(String),
    // FetchedModel 体积远大于 String,装箱避免整个枚举被撑大
    Full(Box<FetchedModel>),
}

/// 厂家模型缓存文件:`<data_dir>/provider_models.json`,
/// 结构 `{provider_id: [FetchedModel]}`(旧版为字符串数组,读取时自动升级)。
pub fn model_cache_path() -> std::path::PathBuf {
    crate::paths::data_dir().join("provider_models.json")
}

/// 读取厂家模型缓存;旧版纯 id 数组自动升级为仅含 id 的 FetchedModel。
pub fn load_model_cache() -> std::collections::HashMap<String, Vec<FetchedModel>> {
    let p = model_cache_path();
    if !p.exists() {
        return Default::default();
    }
    let Ok(s) = std::fs::read_to_string(&p) else {
        return Default::default();
    };
    let Ok(raw) = serde_json::from_str::<std::collections::HashMap<String, Vec<CachedEntry>>>(&s)
    else {
        return Default::default();
    };
    raw.into_iter()
        .map(|(k, list)| {
            let models = list
                .into_iter()
                .map(|e| match e {
                    CachedEntry::Id(s) => FetchedModel::id_only(s),
                    CachedEntry::Full(f) => *f,
                })
                .collect();
            (k, models)
        })
        .collect()
}

/// 保存厂家模型缓存(全量 pretty JSON)。
pub fn save_model_cache(
    cache: &std::collections::HashMap<String, Vec<FetchedModel>>,
) -> Result<(), String> {
    let p = model_cache_path();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir data failed: {e}"))?;
    }
    let text = serde_json::to_string_pretty(cache).map_err(|e| e.to_string())?;
    std::fs::write(&p, text).map_err(|e| format!("write provider_models.json failed: {e}"))
}

/// 从厂家 `/models` 响应解析全量元数据(而不仅是 id)。
/// 字段名兼容多家变体:context_window/context_length、max_output_tokens/max_completion_tokens。
pub fn parse_fetched_models(json: &serde_json::Value) -> Vec<FetchedModel> {
    let Some(arr) = json.get("data").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for m in arr {
        let Some(id) = m
            .get("id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
        else {
            continue;
        };
        let first_u64 =
            |keys: &[&str]| keys.iter().find_map(|k| m.get(*k).and_then(|v| v.as_u64()));
        let modalities = |key: &str| {
            m.get(key)
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        };
        out.push(FetchedModel {
            id,
            name: m
                .get("name")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from),
            context_window: first_u64(&[
                "context_window",
                "context_length",
                "max_context_length",
                "max_context_tokens",
            ]),
            max_output: first_u64(&["max_output_tokens", "max_completion_tokens", "max_output"]),
            input_modalities: modalities("input_modalities"),
            output_modalities: modalities("output_modalities"),
            pricing: parse_vendor_pricing(m.get("pricing")),
            reasoning: None,
        });
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

/// 解析厂家自报价格,兼容两种常见形态:
/// - 国产 OpenAI 兼容/中转站:`{input, output, input_cache_hit, input_cache_miss}`(元/百万 tokens)
/// - OpenRouter:`{prompt, completion, input_cache_reading}`(USD/token,字符串数字)
///   → 乘 1e6 并按固定汇率估算为元/百万,note 标注估算来源
fn parse_vendor_pricing(v: Option<&serde_json::Value>) -> Option<ModelPricing> {
    let p = v?;
    let get_f = |key: &str| {
        p.get(key)
            .and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
            })
            .filter(|x| x.is_finite() && *x > 0.0)
    };
    // 形态一:已是元/百万 tokens
    if let (Some(i), Some(o)) = (get_f("input"), get_f("output")) {
        return Some(ModelPricing {
            input: Some(i),
            output: Some(o),
            input_cache_hit: get_f("input_cache_hit"),
            input_cache_miss: get_f("input_cache_miss"),
            note: p.get("note").and_then(|v| v.as_str()).map(String::from),
            ..Default::default()
        });
    }
    // 形态二:OpenRouter USD/token
    if let (Some(pt), Some(cp)) = (get_f("prompt"), get_f("completion")) {
        let to_cny_m =
            |per_token: f64| (per_token * 1_000_000.0 * USD_TO_CNY * 10_000.0).round() / 10_000.0;
        return Some(ModelPricing {
            input: Some(to_cny_m(pt)),
            output: Some(to_cny_m(cp)),
            input_cache_hit: get_f("input_cache_reading").map(to_cny_m),
            note: Some(format!(
                "OpenRouter USD 刊例按 {USD_TO_CNY} 汇率估算(元/百万 tokens)"
            )),
            ..Default::default()
        });
    }
    None
}

/// 按目标 id 列表增删缓存条目:保留既有条目的元数据(上下文/价格/思考修正),
/// 新 id 补仅含 id 的最小条目,顺序以目标列表为准(设置页手动增删/批量导入共用)。
pub fn merge_fetched_models(existing: &[FetchedModel], ids: &[String]) -> Vec<FetchedModel> {
    ids.iter()
        .map(|id| {
            existing
                .iter()
                .find(|m| &m.id == id)
                .cloned()
                .unwrap_or_else(|| FetchedModel::id_only(id.clone()))
        })
        .collect()
}

/// 厂家卡 id:`vendor-{provider}-{official_id 安全化}`,稳定且与内置/用户卡命名空间隔离。
pub fn vendor_card_id(provider: &str, official_model_id: &str) -> String {
    let safe: String = official_model_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("vendor-{provider}-{safe}")
}

/// 依据拉取缓存派生模型卡:厂家自报字段优先,缺口用内置刊例目录补全;
/// 与内置卡(provider + official_model_id)重合的模型不重复生成(内置卡优先)。
pub fn derive_vendor_cards(
    cache: &std::collections::HashMap<String, Vec<FetchedModel>>,
    builtins: &[ModelCard],
) -> Vec<ModelCard> {
    let mut out = Vec::new();
    for (provider, models) in cache {
        for f in models {
            if builtins
                .iter()
                .any(|c| &c.provider == provider && c.official_model_id == f.id)
            {
                continue;
            }
            let cat = vendor_catalog(provider, &f.id);

            // 模态派生标签,与目录标签合并去重(目录在前)
            let mut tags: Vec<String> = Vec::new();
            if let Some(c) = &cat {
                for t in c.tags {
                    tags.push((*t).into());
                }
            }
            if f.input_modalities.iter().any(|m| m.contains("image"))
                && !tags.iter().any(|t| t == "vision")
            {
                tags.push("vision".into());
            }
            if f.output_modalities.iter().any(|m| m.contains("image"))
                && !tags.iter().any(|t| t == "image")
            {
                tags.push("image".into());
            }

            let pricing = f.pricing.clone().or_else(|| {
                cat.as_ref().and_then(|c| {
                    let (Some(i), Some(o)) = (c.input, c.output) else {
                        return None;
                    };
                    Some(ModelPricing {
                        input: Some(i),
                        output: Some(o),
                        input_cache_hit: c.cache_hit,
                        note: c.note.map(String::from),
                        ..Default::default()
                    })
                })
            });

            let display_name = f
                .name
                .clone()
                .or_else(|| cat.as_ref().map(|c| c.display_name.to_string()))
                .unwrap_or_else(|| f.id.clone());

            out.push(ModelCard {
                id: vendor_card_id(provider, &f.id),
                display_name,
                provider: provider.clone(),
                official_model_id: f.id.clone(),
                context_window: f
                    .context_window
                    .or(cat.as_ref().and_then(|c| c.context_window)),
                max_output: f.max_output.or(cat.as_ref().and_then(|c| c.max_output)),
                cost_tier: cat
                    .map(|c| c.cost_tier.to_string())
                    .unwrap_or_else(|| "standard".into()),
                tags,
                pricing,
                defaults: None,
                memory_injection: None,
            });
        }
    }
    out
}

#[cfg(test)]
#[path = "vendor_tests.rs"]
mod tests;
