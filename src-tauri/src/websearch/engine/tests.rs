//! 搜索引擎配置、MCP 结果解析与端到端切换的测试。

use std::fs;

use crate::mcp::McpToolInfo;

use super::*;

/// 配置文件是共享资源,相关测试必须串行。
static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn config_save_load_roundtrip() {
    let _g = TEST_LOCK.lock().unwrap();
    let cfg = SearchConfig {
        engine: "SearXNG".into(),
        base_url: "http://127.0.0.1:8080/".into(),
        ..Default::default()
    };
    save_config(&cfg).unwrap();
    let got = load_config().unwrap().unwrap();
    assert_eq!(got.engine, "searxng"); // 归一化为小写
    assert_eq!(got.base_url, "http://127.0.0.1:8080"); // 去尾斜杠
    let _ = fs::remove_file(config_path());
}

#[test]
fn config_rejects_unknown_engine() {
    let cfg = SearchConfig {
        engine: "bing".into(),
        base_url: "x".into(),
        ..Default::default()
    };
    assert!(save_config(&cfg).is_err());
}

#[test]
fn config_accepts_all_engines() {
    let _g = TEST_LOCK.lock().unwrap();
    for e in ENGINES {
        let cfg = SearchConfig {
            engine: e.to_string(),
            base_url: "http://x".into(),
            ..Default::default()
        };
        save_config(&cfg).unwrap_or_else(|err| panic!("engine {e} should be accepted: {err}"));
    }
    let _ = fs::remove_file(config_path());
}

#[test]
fn key_id_is_engine_scoped() {
    assert_eq!(key_id("bocha"), "bocha-search");
    assert_eq!(key_id("zhipu"), "zhipu-search");
    assert_eq!(key_id("deepseek"), "deepseek-search");
    assert!(engine_needs_key("bocha"));
    assert!(engine_needs_key("deepseek"));
    assert!(!engine_needs_key("searxng"));
}

#[test]
fn legacy_config_defaults_to_api_mode() {
    // 旧版 search_config.json 只有 engine/base_url:缺省字段必须回落 api
    let cfg: SearchConfig = serde_json::from_str(r#"{"engine":"tavily","base_url":""}"#).unwrap();
    assert_eq!(cfg.mode, "api");
    assert!(cfg.mcp_server.is_empty());
    assert!(cfg.mcp_tool.is_empty());
}

#[test]
fn config_rejects_unknown_mode() {
    let _g = TEST_LOCK.lock().unwrap();
    let cfg = SearchConfig {
        mode: "grpc".into(),
        ..Default::default()
    };
    assert!(save_config(&cfg).is_err());
    assert!(SEARCH_MODES.contains(&"mcp"));
}

#[test]
fn mcp_result_json_is_parsed() {
    let text = r#"{"results":[
      {"title":"Rust 官方","url":"https://www.rust-lang.org/","content":"系统编程语言","published_date":"2026-01-01"},
      {"title":"无链接条目","url":""}
    ]}"#;
    let got = parse_mcp_results(text);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].url, "https://www.rust-lang.org/");
    assert_eq!(got[0].snippet, "系统编程语言");
    assert_eq!(got[0].published.as_deref(), Some("2026-01-01"));
}

#[test]
fn mcp_result_plain_text_falls_back() {
    let got = parse_mcp_results("  Tavily 返回的纯文本摘要  ");
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].snippet, "Tavily 返回的纯文本摘要");
    assert!(parse_mcp_results("   ").is_empty());
}

/// 真实 tavily-mcp 返回的是这种文本格式(带 URL),必须能拆成多条并保留链接。
#[test]
fn mcp_result_tavily_text_format_is_parsed() {
    let text = "Answer: Rust 是系统编程语言\n\
Detailed Results:\n\
\n\
Title: Rust 官网\n\
URL: https://www.rust-lang.org/\n\
Content: Rust 兼顾安全与性能\n\
Raw Content: 很长的正文\n\
Favicon: https://www.rust-lang.org/favicon.ico\n\
\n\
Title: 第二篇\n\
URL: https://example.com/a\n\
Content: 第二段内容\n\
\n\
Images:\n\
[1] URL: https://img.example.com/x.png\n";
    let got = parse_mcp_results(text);
    assert_eq!(got.len(), 2, "文本结果条数异常:{got:?}");
    assert_eq!(got[0].title, "Rust 官网");
    assert_eq!(got[0].url, "https://www.rust-lang.org/");
    assert!(got[0].snippet.contains("系统编程语言") || got[0].snippet.contains("安全与性能"));
    assert_eq!(got[1].url, "https://example.com/a");
    assert!(
        !got.iter().any(|r| r.url.contains("img.example.com")),
        "Images 区污染了结果 URL:{got:?}"
    );
}

#[test]
fn mcp_tool_pick_and_args_follow_schema() {
    let tools = vec![
        McpToolInfo {
            name: "tavily-extract".into(),
            description: String::new(),
            input_schema: serde_json::json!({"type":"object","properties":{"urls":{"type":"array"}}}),
        },
        McpToolInfo {
            name: "tavily-search".into(),
            description: String::new(),
            input_schema: serde_json::json!({"type":"object","properties":{"query":{"type":"string"},"max_results":{"type":"integer"}}}),
        },
    ];
    let picked = pick_search_tool(&tools, "").unwrap();
    assert_eq!(picked.name, "tavily-search");
    // 显式指定优先
    assert_eq!(
        pick_search_tool(&tools, "tavily-extract").unwrap().name,
        "tavily-extract"
    );
    // 只填 schema 声明过的键
    let args = mcp_search_args(picked, "rust", 5);
    assert_eq!(args["query"], "rust");
    assert_eq!(args["max_results"], 5);
    assert!(args.get("include_images").is_none());
}
