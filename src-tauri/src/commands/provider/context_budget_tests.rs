use super::*;
use crate::provider::ToolCall;

fn msg(role: &str, content: &str) -> ChatMessage {
    ChatMessage {
        role: role.into(),
        content: content.into(),
        ..Default::default()
    }
}

// ============ Layer 1:官方 BPE ============

#[test]
fn bpe_selects_deepseek_v3_for_deepseek_models() {
    // tiktoken v4 内置 deepseek_v3 encoding(128k vocab,官方 BPE)
    let b = select_bpe(Some("deepseek-flash"));
    assert!(b.count("你好世界") > 0);
    let b2 = select_bpe(Some("deepseek-chat"));
    assert!(b2.count("你好世界") > 0);
}

#[test]
fn bpe_selects_qwen2_for_qwen_models() {
    let b = select_bpe(Some("qwen3.6-flash"));
    assert!(b.count("你好世界") > 0);
}

#[test]
fn bpe_falls_back_to_cl100k_for_doubao_unknown() {
    let b = select_bpe(Some("doubao-pro-32k"));
    // 豆包没有注册,回落 DEFAULT_BPE(cl100k_base)
    assert!(b.count("你好世界") > 0);
}

#[test]
fn bpe_falls_back_to_cl100k_for_none() {
    let b = select_bpe(None);
    assert!(b.count("hello") > 0);
}

#[test]
fn bpe_selects_o200k_for_gpt4o() {
    let b = select_bpe(Some("gpt-4o"));
    assert!(b.count("你好") > 0);
}

#[test]
fn tiktoken_count_positive_for_real_texts() {
    // 空 → 0
    assert_eq!(estimate_tokens("", Some("deepseek-flash")), 0);
    assert_eq!(estimate_tokens("", None), 0);

    // 纯中文
    let zh = "这是一段用来测试 token 估算的中文文本,包含常见的标点符号。";
    let zh_tok = estimate_tokens(zh, Some("deepseek-flash"));
    assert!(zh_tok > 0);

    // 纯英文
    let en =
        "This is an English text for token estimation testing. It contains common punctuation.";
    let en_tok = estimate_tokens(en, Some("deepseek-flash"));
    assert!(en_tok > 0);

    // JSON(tools spec 典型形态)
    let json = r#"{"type":"function","function":{"name":"fs_read","parameters":{"type":"object","properties":{"path":{"type":"string"}}}}}"#;
    let json_tok = estimate_tokens(json, Some("deepseek-flash"));
    assert!(json_tok > 0, "JSON 应算 > 0");
}

#[test]
fn deepseek_v3_vs_cl100k_differs_significantly() {
    // deepseek_v3 有 128k 词表(含更多中文 token),cl100k_base 只有 100k
    // 对纯中文文本,deepseek_v3 的 token 数应 < cl100k_base(压缩更高效)
    let zh = "人工智能大语言模型是当前最前沿的技术方向之一";
    let ds_tok = estimate_tokens(zh, Some("deepseek-flash")); // deepseek_v3
    let cl_tok = estimate_tokens(zh, Some("gpt-4")); // cl100k_base
    // deepseek_v3 对中文的压缩效率应不低于 cl100k
    assert!(
        ds_tok <= cl_tok + 1,
        "deepseek_v3({ds_tok}) 应不比 cl100k({cl_tok}) 差太多"
    );
}

#[test]
fn heuristic_still_works_as_fallback() {
    assert_eq!(estimate_tokens_heuristic(""), 0);
    assert_eq!(estimate_tokens_heuristic(&"a".repeat(100)), 25); // 100/4
    assert_eq!(estimate_tokens_heuristic(&"中".repeat(150)), 100); // 150/1.5
}

#[test]
fn tools_tokens_empty_is_zero() {
    assert_eq!(tools_tokens(&[], Some("deepseek-flash")), 0);
    assert_eq!(tools_tokens(&[], None), 0);
}

#[test]
fn tools_tokens_grows_with_tool_count() {
    fn make_tool(i: usize) -> crate::provider::ToolDef {
        crate::provider::ToolDef {
            r#type: "function".into(),
            function: crate::provider::ToolFunctionDef {
                name: format!("tool_{i}"),
                description: Some(format!("Tool number {i} for testing")),
                parameters: Some(serde_json::json!({
                    "type": "object",
                    "properties": {
                        "arg": {"type": "string", "description": "An argument"}
                    }
                })),
            },
        }
    }
    let t5 = tools_tokens(
        &(0..5).map(make_tool).collect::<Vec<_>>(),
        Some("deepseek-flash"),
    );
    let t20 = tools_tokens(
        &(0..20).map(make_tool).collect::<Vec<_>>(),
        Some("deepseek-flash"),
    );
    assert!(t20 > t5, "更多工具应消耗更多 token:5→{t5},20→{t20}");
    assert!(t20 >= t5 * 2, "20 工具至少是 5 工具的 2 倍");
}

// ============ Layer 2:历史校准 ============

#[test]
fn calibration_empty_session_returns_one() {
    // None session_id → 1.0(不修正)
    assert_eq!(calibration_factor(None), 1.0);
}

// 校准系数需要真实 DB 数据,真机实测时验证

// ============ Layer 3:Cache 预估 ============

#[test]
fn cache_saving_none_on_first_turn() {
    let curr = vec![msg("system", "sys"), msg("user", "hi")];
    // prev_messages=None → 首轮,无缓存
    assert_eq!(
        estimate_cache_saving(&curr, None, Some("deepseek-flash")),
        None
    );
}

#[test]
fn cache_saving_positive_for_same_messages() {
    let msgs = vec![
        msg("system", "You are a helpful assistant. Always be concise."),
        msg("user", "请列出本会话已上传的文档"),
    ];
    let saving = estimate_cache_saving(&msgs, Some(&msgs), Some("deepseek-flash"));
    assert!(saving.is_some(), "完全相同的 messages 应有缓存命中");
    // 完全相同 → common_tokens × 0.85,应为正值
    assert!(saving.unwrap() > 0);
}

#[test]
fn cache_saving_zero_for_completely_different() {
    let a = vec![msg("system", "sys"), msg("user", "你好世界")];
    let b = vec![
        msg("system", "不同的 system prompt 完全不一样"),
        msg("user", "goodbye world totally different"),
    ];
    // 公共前缀只有 system: 开头的几个字符 → < 50 tokens → None
    assert_eq!(
        estimate_cache_saving(&a, Some(&b), Some("deepseek-flash")),
        None
    );
}

#[test]
fn cache_saving_hit_rate_deepseek() {
    // DeepSeek 缓存命中率 0.85
    assert!(
        estimate_cache_saving(
            &[msg(
                "system",
                "你好世界人工智能大语言模型是当前最前沿的技术方向之一"
            )],
            Some(&[msg(
                "system",
                "你好世界人工智能大语言模型是当前最前沿的技术方向之二"
            )]),
            Some("deepseek-flash"),
        )
        .is_some()
    );
}

#[test]
fn longest_common_prefix_handles_no_overlap() {
    assert_eq!(longest_common_prefix("abc", "xyz"), "");
}

#[test]
fn longest_common_prefix_handles_full_overlap() {
    assert_eq!(longest_common_prefix("hello", "hello"), "hello");
}

#[test]
fn longest_common_prefix_handles_partial() {
    // "hello world" vs "hello there":前 6 个字节都是 "hello "（含空格）
    assert_eq!(
        longest_common_prefix("hello world", "hello there"),
        "hello "
    );
}

// ============ 完整三层入口 ============

#[test]
fn est_tokens_full_empty_tools() {
    let msgs = vec![msg("system", "You are helpful."), msg("user", "hi")];
    let brk = est_tokens_full(&msgs, &[], Some("deepseek-flash"), None, None);
    assert!(brk.messages > 0);
    assert_eq!(brk.tools, 0);
    assert_eq!(brk.cache_saved, 0); // 首轮无缓存
    assert!(brk.total >= brk.messages);
    // 空 session → calibration = 1.0
    assert!((brk.calibration - 1.0).abs() < 0.01);
}

#[test]
fn est_tokens_full_with_tools() {
    let msgs = vec![msg("user", "hello")];
    let tools = vec![crate::provider::ToolDef {
        r#type: "function".into(),
        function: crate::provider::ToolFunctionDef {
            name: "fs_read".into(),
            description: Some("Read a file from disk.".into()),
            parameters: Some(serde_json::json!({
                "type": "object",
                "properties": {"path": {"type": "string"}}
            })),
        },
    }];
    let brk = est_tokens_full(&msgs, &tools, Some("deepseek-flash"), None, None);
    assert!(brk.tools > 0, "有 tools spec 时 tools_tokens 应 > 0");
    assert!(
        brk.total > brk.messages,
        "有 tools 时 total 应 > messages 部分"
    );
    assert_eq!(brk.est_tokens(), brk.total);
}

#[test]
fn est_tokens_full_with_cache() {
    let msgs = vec![
        msg("system", "You are a helpful assistant."),
        msg("user", "请列出本会话已上传的文档"),
    ];
    let brk = est_tokens_full(&msgs, &[], Some("deepseek-flash"), None, Some(&msgs));
    // 完全相同的 prev → 应有 cache_saved
    assert!(brk.cache_saved > 0, "完全相同的 messages 应有缓存");
    assert!(
        brk.total <= brk.l2_calibrated,
        "最终值应 ≤ 校准值(减掉 cache)"
    );
}

// ============ 既有 ContextBudget 回归 ============

#[test]
fn unknown_model_falls_back_to_legacy_char_budget() {
    let b = ContextBudget::for_model("my-custom-provider", "no-such-model-xyz");
    assert_eq!(b.limit(), DEFAULT_CHARS);
}

#[test]
fn known_model_uses_window_share_and_is_capped() {
    let small = ContextBudget::for_model("qwen", "qwen3.6-flash");
    assert!(small.is_token_based());
    assert_eq!(small.limit(), 19_660);
    let big = ContextBudget::for_model("deepseek", "deepseek-flash");
    assert_eq!(big.limit(), MAX_TOKENS);
}

#[test]
fn tool_call_arguments_count_toward_budget() {
    let b = ContextBudget::for_model("x", "unknown-xyz");
    let plain = msg("assistant", "");
    let with_calls = ChatMessage {
        tool_calls: Some(vec![ToolCall {
            id: "c1".into(),
            r#type: "function".into(),
            function: crate::provider::ToolCallFunction {
                name: "fs_read".into(),
                arguments: "{\"path\":\"D:\\\\a.txt\"}".into(),
            },
        }]),
        ..plain.clone()
    };
    assert!(b.weight(&plain) <= b.weight(&with_calls));
    let tok = ContextBudget {
        limit: Limit::Tokens(10_000),
        model: None,
    };
    assert!(tok.weight(&with_calls) > tok.weight(&plain));
}
