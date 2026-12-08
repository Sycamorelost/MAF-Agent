//! 思考参数映射单测(从 tests.rs 拆出)。

use super::OpenAiCompat;
use crate::provider::{ChatMessage, EffortLevel, ReasoningSpec};

fn apply(provider_id: &str, model: &str, spec: ReasoningSpec) -> serde_json::Value {
    let mut body = serde_json::json!({});
    OpenAiCompat::apply_reasoning_params(&mut body, provider_id, model, spec);
    body
}

#[test]
fn reasoning_params_openai_effort_and_off() {
    let b = apply(
        "openai",
        "gpt-5.2",
        ReasoningSpec::Effort {
            level: EffortLevel::Ultra,
        },
    );
    assert_eq!(b["reasoning_effort"], "high"); // Ultra 退化到 high
    // gpt-5 系 Off → minimal 近似关闭
    let b2 = apply("openai", "gpt-5", ReasoningSpec::Off);
    assert_eq!(b2["reasoning_effort"], "minimal");
    // o 系列不认 minimal → 不发
    assert!(
        apply("openai", "o3", ReasoningSpec::Off)
            .get("reasoning_effort")
            .is_none()
    );
}

#[test]
fn reasoning_params_deepseek_effort_ladder() {
    let l = apply(
        "deepseek",
        "deepseek-v3.2",
        ReasoningSpec::Effort {
            level: EffortLevel::Light,
        },
    );
    assert_eq!(l["thinking"]["type"], "enabled");
    assert_eq!(l["reasoning_effort"], "low");
    let m = apply(
        "deepseek",
        "deepseek-v3.2",
        ReasoningSpec::Effort {
            level: EffortLevel::Medium,
        },
    );
    assert_eq!(m["reasoning_effort"], "high"); // Medium 向上退化
    let u = apply(
        "deepseek",
        "deepseek-reasoner",
        ReasoningSpec::Effort {
            level: EffortLevel::Ultra,
        },
    );
    assert_eq!(u["reasoning_effort"], "max");
    let off = apply("deepseek", "deepseek-v3.2", ReasoningSpec::Off);
    assert_eq!(off["thinking"]["type"], "disabled");
}

#[test]
fn reasoning_params_kimi_k3_vs_k26() {
    // K3:不可关,仅顶层 effort,不发 thinking.type
    let k3 = apply(
        "kimi",
        "kimi-k3-latest",
        ReasoningSpec::Effort {
            level: EffortLevel::Medium,
        },
    );
    assert_eq!(k3["reasoning_effort"], "high");
    assert!(k3.get("thinking").is_none());
    assert!(
        apply("kimi", "kimi-k3-latest", ReasoningSpec::Off)
            .get("reasoning_effort")
            .is_none()
    );
    // K2.6:仅开关
    let k26 = apply(
        "kimi",
        "kimi-k2.6",
        ReasoningSpec::Effort {
            level: EffortLevel::Ultra,
        },
    );
    assert_eq!(k26["thinking"]["type"], "enabled");
    assert!(k26.get("reasoning_effort").is_none());
    let k26off = apply("kimi", "kimi-k2.6", ReasoningSpec::Off);
    assert_eq!(k26off["thinking"]["type"], "disabled");
}

#[test]
fn reasoning_params_qwen_budget_ladder() {
    let l = apply(
        "qwen",
        "qwen3-max",
        ReasoningSpec::Effort {
            level: EffortLevel::Light,
        },
    );
    assert_eq!(l["enable_thinking"], true);
    assert_eq!(l["thinking_budget"], 2048);
    let h = apply(
        "qwen",
        "qwen-plus",
        ReasoningSpec::Effort {
            level: EffortLevel::High,
        },
    );
    assert_eq!(h["thinking_budget"], 24576);
    // Ultra 不设上限:不发送 thinking_budget
    let u = apply(
        "qwen",
        "qwen3-max",
        ReasoningSpec::Effort {
            level: EffortLevel::Ultra,
        },
    );
    assert_eq!(u["enable_thinking"], true);
    assert!(u.get("thinking_budget").is_none());
    let off = apply("qwen", "qwen3-max", ReasoningSpec::Off);
    assert_eq!(off["enable_thinking"], false);
}

#[test]
fn reasoning_params_zhipu_glm53_locked_on() {
    // GLM-5.3:不可关,Off 防御性不发任何参数
    assert!(
        apply("zhipu", "glm-5.3", ReasoningSpec::Off)
            .get("thinking")
            .is_none()
    );
    let u = apply(
        "zhipu",
        "glm-5.3",
        ReasoningSpec::Effort {
            level: EffortLevel::Ultra,
        },
    );
    assert_eq!(u["thinking"]["type"], "enabled");
    assert_eq!(u["reasoning_effort"], "max");
    // GLM-5.2:全档
    let m = apply(
        "zhipu",
        "glm-5.2",
        ReasoningSpec::Effort {
            level: EffortLevel::Medium,
        },
    );
    assert_eq!(m["reasoning_effort"], "medium");
    // GLM-4.6:仅开关无档
    let g46 = apply(
        "zhipu",
        "glm-4.6",
        ReasoningSpec::Effort {
            level: EffortLevel::Ultra,
        },
    );
    assert_eq!(g46["thinking"]["type"], "enabled");
    assert!(g46.get("reasoning_effort").is_none());
    assert_eq!(
        apply("zhipu", "glm-4.6", ReasoningSpec::Off)["thinking"]["type"],
        "disabled"
    );
}

#[test]
fn reasoning_params_custom_only_standard_field() {
    // 自定义模板:只发 reasoning_effort,不发扩展字段(中转站兼容)
    let b = apply(
        "my-relay",
        "some-model",
        ReasoningSpec::Effort {
            level: EffortLevel::High,
        },
    );
    assert_eq!(b["reasoning_effort"], "high");
    assert!(b.get("thinking").is_none());
    assert!(b.get("enable_thinking").is_none());
    assert!(
        apply("my-relay", "some-model", ReasoningSpec::Off)
            .get("reasoning_effort")
            .is_none()
    );
}

/// 回归:多轮工具调用依赖 assistant.tool_calls 与 tool.tool_call_id 正确序列化,
/// 缺任一字段 OpenAI 兼容端点会直接 400。
#[test]
fn serialize_assistant_tool_calls_and_tool_result_messages() {
    use crate::provider::{ToolCall, ToolCallFunction};

    let assistant = ChatMessage {
        role: "assistant".into(),
        content: String::new(),
        images: vec![],
        tool_calls: Some(vec![ToolCall {
            id: "call_1".into(),
            r#type: "function".into(),
            function: ToolCallFunction {
                name: "echo".into(),
                arguments: r#"{"text":"hi"}"#.into(),
            },
        }]),
        ..Default::default()
    };
    let v = OpenAiCompat::serialize_message(&assistant, false);
    let calls = v["tool_calls"]
        .as_array()
        .expect("必须输出 tool_calls 数组");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["id"], "call_1");
    assert_eq!(calls[0]["type"], "function");
    assert_eq!(calls[0]["function"]["name"], "echo");
    assert!(
        v.get("tool_call_id").is_none(),
        "assistant 消息不应带 tool_call_id"
    );

    let tool_msg = ChatMessage {
        role: "tool".into(),
        content: "echo:hi".into(),
        images: vec![],
        tool_call_id: Some("call_1".into()),
        ..Default::default()
    };
    let v = OpenAiCompat::serialize_message(&tool_msg, false);
    assert_eq!(v["role"], "tool");
    assert_eq!(v["tool_call_id"], "call_1");
    assert_eq!(v["content"], "echo:hi");
    assert!(v.get("tool_calls").is_none(), "tool 消息不应带 tool_calls");
}

/// 回归:普通消息不得携带任何工具字段(避免污染旧端点请求)。
#[test]
fn serialize_plain_message_has_no_tool_fields() {
    let m = ChatMessage {
        role: "user".into(),
        content: "hi".into(),
        images: vec![],
        ..Default::default()
    };
    let v = OpenAiCompat::serialize_message(&m, false);
    assert!(v.get("tool_calls").is_none());
    assert!(v.get("tool_call_id").is_none());
}
