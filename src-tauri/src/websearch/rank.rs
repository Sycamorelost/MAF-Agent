#![allow(dead_code)]

use async_trait::async_trait;

use super::engine::{RawSearchResult, SearchEngine};
use super::fetch::{execute, read_body};

/// 智谱 BigModel web-search-pro(国内,GLM 用户的 web 搜索工具)。
/// 文档:`POST {base}/api/paas/v4/tools`,Bearer 鉴权。
pub struct Zhipu {
    pub(crate) base_url: String,
    pub(crate) api_key: String,
    pub(crate) client: reqwest::Client,
}

#[async_trait]
impl SearchEngine for Zhipu {
    fn name(&self) -> &str {
        "zhipu"
    }

    async fn search(&self, query: &str, max_results: u32) -> Result<Vec<RawSearchResult>, String> {
        let url = format!("{}/api/paas/v4/tools", self.base_url);
        let resp = execute(
            &self.client,
            self.client
                .post(&url)
                .bearer_auth(&self.api_key)
                .json(&serde_json::json!({
                    "tool": "web-search-pro",
                    "stream": false,
                    "messages": [{"role": "user", "content": query}],
                })),
            "智谱",
        )
        .await?;

        let status = resp.status();
        let body = read_body(resp, "智谱").await?;
        if !status.is_success() {
            return Err(format!(
                "智谱 HTTP {}: {}",
                status.as_u16(),
                body.chars().take(200).collect::<String>()
            ));
        }

        let v: serde_json::Value =
            serde_json::from_str(&body).map_err(|e| format!("智谱响应解析失败: {e}"))?;
        if let Some(err) = v.get("error") {
            let msg = err
                .get("message")
                .and_then(|m| m.as_str())
                .unwrap_or("未知错误");
            return Err(format!("智谱错误: {msg}"));
        }

        // 结果在 choices[0].message.tool_calls[] 中 type == "search_result" 的项里
        let mut out: Vec<RawSearchResult> = Vec::new();
        if let Some(tcs) = v
            .pointer("/choices/0/message/tool_calls")
            .and_then(|t| t.as_array())
        {
            for tc in tcs {
                if tc.get("type").and_then(|t| t.as_str()) != Some("search_result") {
                    continue;
                }
                if let Some(arr) = tc.get("search_result").and_then(|r| r.as_array()) {
                    for item in arr {
                        let url = item
                            .get("link")
                            .or_else(|| item.get("url"))
                            .and_then(|u| u.as_str())
                            .unwrap_or("")
                            .to_string();
                        if url.is_empty() {
                            continue;
                        }
                        out.push(RawSearchResult {
                            title: item
                                .get("title")
                                .and_then(|t| t.as_str())
                                .unwrap_or("(无标题)")
                                .to_string(),
                            url,
                            snippet: item
                                .get("content")
                                .and_then(|c| c.as_str())
                                .unwrap_or("")
                                .to_string(),
                            summary: None,
                            published: item
                                .get("publish_date")
                                .and_then(|d| d.as_str())
                                .map(|s| s.to_string()),
                        });
                        if out.len() >= max_results as usize {
                            break;
                        }
                    }
                }
            }
        }
        out.truncate(max_results as usize);
        Ok(out)
    }
}

/// DeepSeek 官方 Search API(2026-10-17 开放,自家搜索引擎)。
/// 文档:`POST {base}/v1/tools/search`,Bearer 鉴权(与 DeepSeek 对话 API 同 Key)。
/// 独立请求仅成功且有结果时计费;失败/空结果不计费,具体价格以官方文档为准。
pub struct DeepseekSearch {
    pub(crate) base_url: String,
    pub(crate) api_key: String,
    pub(crate) client: reqwest::Client,
}

#[async_trait]
impl SearchEngine for DeepseekSearch {
    fn name(&self) -> &str {
        "deepseek"
    }

    async fn search(&self, query: &str, max_results: u32) -> Result<Vec<RawSearchResult>, String> {
        let url = format!("{}/v1/tools/search", self.base_url);
        // DeepSeek 搜索接口限制 query ≤128 字符;过长查询(如整段用户输入)直接截断
        let query: String = query.chars().take(128).collect();
        let resp = execute(
            &self.client,
            self.client
                .post(&url)
                .bearer_auth(&self.api_key)
                .json(&serde_json::json!({
                    "query": query.clone(),
                    "ori_question": query,
                    "count": max_results.clamp(1, 50),
                    // 不拉全文:控制延迟与上下文体积,snippet/summary 已够注入与展示
                    "need_content": false,
                })),
            "DeepSeek 搜索",
        )
        .await?;

        let status = resp.status();
        let body = read_body(resp, "DeepSeek 搜索").await?;
        if !status.is_success() {
            // OpenAI 兼容错误格式:{error:{message,...}}
            let msg = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|v| {
                    v.pointer("/error/message")
                        .and_then(|m| m.as_str())
                        .map(|s| s.to_string())
                })
                .unwrap_or_else(|| body.chars().take(200).collect());
            let hint = match status.as_u16() {
                401 => "(API Key 无效,请检查设置)",
                402 => "(账户余额不足,请到 DeepSeek 开放平台充值)",
                429 => "(超过 5 QPS 限流,请稍后重试)",
                _ => "",
            };
            return Err(format!(
                "DeepSeek 搜索 HTTP {}: {}{}",
                status.as_u16(),
                msg,
                hint
            ));
        }

        let v: serde_json::Value =
            serde_json::from_str(&body).map_err(|e| format!("DeepSeek 搜索响应解析失败: {e}"))?;
        Ok(parse_deepseek_results(&v, max_results))
    }
}

/// 按官方 rerank_score（主）与 authority（次）稳定排序；snippet 留给 UI，summary 留给模型。
fn parse_deepseek_results(v: &serde_json::Value, max_results: u32) -> Vec<RawSearchResult> {
    fn score(item: &serde_json::Value) -> f64 {
        item.get("rerank_score")
            .and_then(|v| v.as_f64())
            .unwrap_or(-1.0)
    }
    fn authority(item: &serde_json::Value) -> i64 {
        item.get("authority").and_then(|v| v.as_i64()).unwrap_or(-1)
    }
    let Some(arr) = v.get("results").and_then(|r| r.as_array()) else {
        return Vec::new();
    };
    let mut items: Vec<_> = arr
        .iter()
        .filter(|item| {
            item.get("url")
                .and_then(|u| u.as_str())
                .is_some_and(|url| !url.trim().is_empty())
        })
        .collect();
    items.sort_by(|a, b| {
        score(b)
            .total_cmp(&score(a))
            .then_with(|| authority(b).cmp(&authority(a)))
    });
    items
        .into_iter()
        .take(max_results as usize)
        .map(|item| {
            let summary = item
                .get("summary")
                .and_then(|s| s.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string);
            RawSearchResult {
                title: item
                    .get("title")
                    .and_then(|t| t.as_str())
                    .unwrap_or("(无标题)")
                    .to_string(),
                url: item
                    .get("url")
                    .and_then(|u| u.as_str())
                    .unwrap_or("")
                    .to_string(),
                snippet: item
                    .get("snippet")
                    .and_then(|s| s.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .or(summary.as_deref())
                    .unwrap_or("")
                    .to_string(),
                summary,
                published: item
                    .get("date")
                    .and_then(|d| d.as_str())
                    .map(|s| s.to_string()),
            }
        })
        .collect()
}

#[cfg(test)]
mod deepseek_tests {
    use super::*;

    #[test]
    fn ranks_results_and_keeps_display_and_model_summaries_separate() {
        let value = serde_json::json!({"results": [
            {"title":"低相关","url":"https://example.com/low","snippet":"短摘要","summary":"模型长摘要","rerank_score":0.8,"authority":4},
            {"title":"高相关","url":"https://example.com/high","snippet":"UI 摘要","summary":"模型应读摘要","rerank_score":2.4,"authority":3},
            {"title":"无摘要","url":"https://example.com/fallback","snippet":"回退摘要","rerank_score":1.0}
        ]});
        let out = parse_deepseek_results(&value, 3);
        assert_eq!(out[0].title, "高相关");
        assert_eq!(out[0].snippet, "UI 摘要");
        assert_eq!(out[0].summary.as_deref(), Some("模型应读摘要"));
        assert_eq!(out[1].title, "无摘要");
        assert!(out[1].summary.is_none());
        assert_eq!(out[2].title, "低相关");
    }
}
