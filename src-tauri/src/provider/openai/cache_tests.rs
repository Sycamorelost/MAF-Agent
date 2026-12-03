//! 缓存口径单测(D9):inclusive / exclusive / 缺输入 / Done 保留 total。
//!
//! 语义在解析层一次判定,落库后聚合只做求和;这里只验证解析产物。

use super::OpenAiCompat;
use crate::provider::{CacheMode, StreamChunk};

/// V17:缓存命中 token 解析 + reasoning 兜底(output < reasoning 时取 reasoning)。
#[test]
fn parse_usage_cached_tokens_and_reasoning_floor() {
    let data = r#"{"choices":[{"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":100,"completion_tokens":20,"total_tokens":120,"prompt_tokens_details":{"cached_tokens":60},"completion_tokens_details":{"reasoning_tokens":30}}}"#;
    match OpenAiCompat::parse_chunk(data) {
        Some(StreamChunk::Done {
            prompt_tokens,
            completion_tokens,
            total_tokens,
            reasoning_tokens,
            cached_tokens,
            uncached_input_tokens,
            cache_mode,
            ..
        }) => {
            assert_eq!(prompt_tokens, Some(100));
            assert_eq!(
                completion_tokens,
                Some(30),
                "reasoning 已含在 output 内,不得小于 reasoning"
            );
            assert_eq!(reasoning_tokens, Some(30));
            assert_eq!(cached_tokens, Some(60));
            assert_eq!(cache_mode, CacheMode::OpenaiInclusive);
            assert_eq!(uncached_input_tokens, Some(40), "未命中 = 100 - 60");
            assert_eq!(
                total_tokens,
                Some(120),
                "finish_reason 分支不得丢弃 total_tokens"
            );
        }
        _ => panic!("expected done"),
    }
}

/// D9 · OpenAI 包含式:prompt_tokens 已含命中,未命中 = 输入 - 命中。
#[test]
fn parse_openai_inclusive_uncached_is_input_minus_cached() {
    let data = r#"{"choices":[],"usage":{"prompt_tokens":100,"completion_tokens":20,"total_tokens":120,"prompt_tokens_details":{"cached_tokens":40}}}"#;
    match OpenAiCompat::parse_chunk(data) {
        Some(StreamChunk::Usage {
            input_tokens,
            cached_tokens,
            uncached_input_tokens,
            cache_write_tokens,
            cache_mode,
            ..
        }) => {
            assert_eq!(input_tokens, Some(100), "包含式:总输入就是 prompt_tokens");
            assert_eq!(cached_tokens, Some(40));
            assert_eq!(uncached_input_tokens, Some(60));
            assert_eq!(cache_write_tokens, None, "OpenAI 无缓存写入概念");
            assert_eq!(cache_mode, CacheMode::OpenaiInclusive);
        }
        _ => panic!("expected usage"),
    }
}

/// D9 · 平铺 cached_tokens(与 prompt_tokens 同级)同样按包含式处理。
#[test]
fn parse_flat_cached_tokens_is_inclusive_too() {
    let data =
        r#"{"choices":[],"usage":{"prompt_tokens":100,"completion_tokens":0,"cached_tokens":40}}"#;
    match OpenAiCompat::parse_chunk(data) {
        Some(StreamChunk::Usage {
            uncached_input_tokens,
            cache_mode,
            ..
        }) => {
            assert_eq!(uncached_input_tokens, Some(60));
            assert_eq!(cache_mode, CacheMode::OpenaiInclusive);
        }
        _ => panic!("expected usage"),
    }
}

/// D9 · Anthropic 排他式:input_tokens 不含缓存读写,写入计入未命中、不计入命中。
#[test]
fn parse_anthropic_exclusive_sums_read_and_creation() {
    let data = r#"{"choices":[],"usage":{"prompt_tokens":10,"completion_tokens":5,"cache_read_input_tokens":60,"cache_creation_input_tokens":5}}"#;
    match OpenAiCompat::parse_chunk(data) {
        Some(StreamChunk::Usage {
            input_tokens,
            cached_tokens,
            cache_write_tokens,
            uncached_input_tokens,
            cache_mode,
            ..
        }) => {
            assert_eq!(input_tokens, Some(75), "总输入 = 10 + 60 + 5");
            assert_eq!(cached_tokens, Some(60));
            assert_eq!(cache_write_tokens, Some(5));
            assert_eq!(
                uncached_input_tokens,
                Some(15),
                "未命中 = 10 + 5(写入不算命中)"
            );
            assert_eq!(cache_mode, CacheMode::AnthropicExclusive);
        }
        _ => panic!("expected usage"),
    }
}

/// 缺输入总量时不推断未命中:不得把命中当成全部输入,制造假的 100% 命中率。
#[test]
fn parse_missing_input_keeps_cache_unknown() {
    let data = r#"{"choices":[],"usage":{"completion_tokens":5,"cached_tokens":60}}"#;
    match OpenAiCompat::parse_chunk(data) {
        Some(StreamChunk::Usage {
            input_tokens,
            cached_tokens,
            uncached_input_tokens,
            cache_mode,
            ..
        }) => {
            assert_eq!(input_tokens, None);
            assert_eq!(cached_tokens, None, "输入缺失 → 命中数值不可用");
            assert_eq!(uncached_input_tokens, None);
            assert_eq!(cache_mode, CacheMode::Unknown);
        }
        _ => panic!("expected usage"),
    }
}

/// Done 必须保留 total_tokens(否则缺 total 的厂商总览会少算)。
#[test]
fn parse_done_keeps_total_tokens() {
    let data = r#"{"choices":[{"index":0,"delta":{},"finish_reason":"length"}],"usage":{"prompt_tokens":10,"completion_tokens":20,"total_tokens":30}}"#;
    match OpenAiCompat::parse_chunk(data) {
        Some(StreamChunk::Done { total_tokens, .. }) => {
            assert_eq!(total_tokens, Some(30));
        }
        _ => panic!("expected done"),
    }
}
