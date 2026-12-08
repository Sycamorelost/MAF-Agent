//! OpenAI 兼容 Provider 单测:chunk 解析 / 图像响应 / 消息序列化 / 思考参数映射。

use super::OpenAiCompat;
use crate::provider::{ChatMessage, StreamChunk};

#[test]
fn parse_delta() {
    let data =
        r#"{"id":"x","choices":[{"index":0,"delta":{"content":"你好"},"finish_reason":null}]}"#;
    match OpenAiCompat::parse_chunk(data) {
        Some(StreamChunk::Delta { content }) => assert_eq!(content, "你好"),
        _ => panic!("expected delta"),
    }
}

#[test]
fn parse_done() {
    let data = r#"{"choices":[{"index":0,"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":10,"completion_tokens":20}}"#;
    match OpenAiCompat::parse_chunk(data) {
        Some(StreamChunk::Done {
            finish_reason,
            prompt_tokens,
            completion_tokens,
            ..
        }) => {
            assert_eq!(finish_reason, Some("stop".into()));
            assert_eq!(prompt_tokens, Some(10));
            assert_eq!(completion_tokens, Some(20));
        }
        _ => panic!("expected done"),
    }
}

#[test]
fn parse_done_marker() {
    match OpenAiCompat::parse_chunk("[DONE]") {
        Some(StreamChunk::Done { .. }) => {}
        _ => panic!("expected done"),
    }
}

#[test]
fn parse_garbage_returns_none() {
    assert!(OpenAiCompat::parse_chunk("not json").is_none());
}

/// stream_options.include_usage 的收尾 chunk:choices 为空、仅带 usage。
#[test]
fn parse_usage_only_chunk() {
    let data =
        r#"{"choices":[],"usage":{"prompt_tokens":12,"completion_tokens":34,"total_tokens":46}}"#;
    match OpenAiCompat::parse_chunk(data) {
        Some(StreamChunk::Usage {
            input_tokens,
            output_tokens,
            total_tokens,
            ..
        }) => {
            assert_eq!(input_tokens, Some(12));
            assert_eq!(output_tokens, Some(34));
            assert_eq!(total_tokens, Some(46));
        }
        _ => panic!("expected usage"),
    }
}

/// 空 choices 且无 usage 的 chunk 仍被忽略。
#[test]
fn parse_empty_choices_without_usage_is_none() {
    assert!(OpenAiCompat::parse_chunk(r#"{"choices":[]}"#).is_none());
    assert!(OpenAiCompat::parse_chunk(r#"{"choices":[],"usage":null}"#).is_none());
}

#[test]
fn serialize_plain_message_keeps_string_content() {
    let m = ChatMessage {
        role: "user".into(),
        content: "你好".into(),
        images: vec![],
        ..Default::default()
    };
    let v = OpenAiCompat::serialize_message(&m, false);
    assert_eq!(v["content"], serde_json::json!("你好"));
}

/// DeepSeek 思考模式:assistant 的 reasoning_content 需原样回传;其余场景不下发。
#[test]
fn serialize_reasoning_content_only_when_requested() {
    let m = ChatMessage {
        role: "assistant".into(),
        content: "答案".into(),
        reasoning_content: Some("先分析再作答".into()),
        ..Default::default()
    };
    let v = OpenAiCompat::serialize_message(&m, true);
    assert_eq!(v["reasoning_content"], serde_json::json!("先分析再作答"));
    let v = OpenAiCompat::serialize_message(&m, false);
    assert!(v.get("reasoning_content").is_none());
}

#[test]
fn serialize_vision_message_builds_content_array() {
    let m = ChatMessage {
        role: "user".into(),
        content: "看图说话".into(),
        images: vec![
            "data:image/png;base64,AAA".into(),
            "data:image/png;base64,BBB".into(),
        ],
        ..Default::default()
    };
    let v = OpenAiCompat::serialize_message(&m, false);
    let parts = v["content"].as_array().expect("content should be array");
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0]["type"], "text");
    assert_eq!(parts[0]["text"], "看图说话");
    assert_eq!(parts[1]["type"], "image_url");
    assert_eq!(parts[1]["image_url"]["url"], "data:image/png;base64,AAA");
    assert_eq!(parts[2]["image_url"]["url"], "data:image/png;base64,BBB");
}

// ── v1.9.0 工作块 I:思考流解析 ────────────────────────────────────────────

#[test]
fn parse_reasoning_content_chunk() {
    let data = r#"{"choices":[{"index":0,"delta":{"reasoning_content":"我先想想"},"finish_reason":null}]}"#;
    match OpenAiCompat::parse_chunk(data) {
        Some(StreamChunk::Reasoning { content }) => assert_eq!(content, "我先想想"),
        _ => panic!("expected reasoning"),
    }
}

/// OpenRouter 风格 delta.reasoning 兜底。
#[test]
fn parse_reasoning_fallback_field() {
    let data = r#"{"choices":[{"index":0,"delta":{"reasoning":"think..."},"finish_reason":null}]}"#;
    match OpenAiCompat::parse_chunk(data) {
        Some(StreamChunk::Reasoning { content }) => assert_eq!(content, "think..."),
        _ => panic!("expected reasoning"),
    }
}

/// 思考与正文分帧:reasoning chunk 优先返回,不吞正文。
#[test]
fn parse_content_after_reasoning_not_swallowed() {
    let data = r#"{"choices":[{"index":0,"delta":{"content":"答案"},"finish_reason":null}]}"#;
    match OpenAiCompat::parse_chunk(data) {
        Some(StreamChunk::Delta { content }) => assert_eq!(content, "答案"),
        _ => panic!("expected delta"),
    }
    // 空字符串思考不产生 chunk
    let empty =
        r#"{"choices":[{"index":0,"delta":{"reasoning_content":""},"finish_reason":null}]}"#;
    assert!(OpenAiCompat::parse_chunk(empty).is_none());
}

/// OpenAI 官方:思考仅计数,收尾 chunk usage.completion_tokens_details.reasoning_tokens。
#[test]
fn parse_usage_reasoning_tokens_nested() {
    let data = r#"{"choices":[],"usage":{"prompt_tokens":10,"completion_tokens":50,"total_tokens":60,"completion_tokens_details":{"reasoning_tokens":38}}}"#;
    match OpenAiCompat::parse_chunk(data) {
        Some(StreamChunk::Usage {
            reasoning_tokens, ..
        }) => {
            assert_eq!(reasoning_tokens, Some(38));
        }
        _ => panic!("expected usage"),
    }
}

/// 国产厂商平铺 reasoning_tokens 兜底。
#[test]
fn parse_usage_reasoning_tokens_flat() {
    let data = r#"{"choices":[{"index":0,"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":10,"completion_tokens":50,"reasoning_tokens":30}}"#;
    match OpenAiCompat::parse_chunk(data) {
        Some(StreamChunk::Done {
            reasoning_tokens, ..
        }) => {
            assert_eq!(reasoning_tokens, Some(30));
        }
        _ => panic!("expected done"),
    }
}

// ── v1.9.0 工作块 I:五家参数映射(improving.md §1.4) ─────────────────────
