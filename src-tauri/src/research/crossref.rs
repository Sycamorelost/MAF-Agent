//! Crossref HTTP 层：Work 结构、带缓存的抓取。
//!
//! 与 `verify.rs` 分工：这边只负责「取回来并反序列化」，比对规则在上层。

use serde::Deserialize;

use crate::research::cache;

#[derive(Debug, Deserialize)]
pub(super) struct CrossrefContainer {
    pub(super) message: CrossrefMessage,
}

#[derive(Debug, Deserialize)]
#[allow(non_snake_case)]
pub(super) struct CrossrefMessage {
    pub(super) title: Option<Vec<String>>,
    pub(super) issued: Option<CrossrefIssued>,
    pub(super) author: Option<Vec<CrossrefAuthor>>,
    pub(super) DOI: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct CrossrefIssued {
    #[serde(rename = "date-parts")]
    pub(super) date_parts: Option<Vec<Vec<i32>>>,
}

#[derive(Debug, Deserialize)]
pub(super) struct CrossrefAuthor {
    pub(super) family: Option<String>,
    pub(super) given: Option<String>,
    pub(super) name: Option<String>,
}

pub(super) async fn fetch_doi(doi: &str) -> Result<CrossrefMessage, String> {
    let url = format!("https://api.crossref.org/works/{doi}");
    let text = fetch(&url).await?;
    let container: CrossrefContainer =
        serde_json::from_str(&text).map_err(|e| format!("Crossref JSON 解析失败: {e}"))?;
    Ok(container.message)
}

pub(super) async fn fetch_by_title(title: &str) -> Result<Option<CrossrefMessage>, String> {
    let q = title.replace(' ', "+");
    let url = format!("https://api.crossref.org/works?query.title={q}&rows=3");
    let text = fetch(&url).await?;
    let container: CrossrefContainer =
        serde_json::from_str(&text).map_err(|e| format!("Crossref 搜索解析失败: {e}"))?;
    Ok(Some(container.message))
}

async fn fetch(url: &str) -> Result<String, String> {
    if let Some(cached) = cache::get(url) {
        return String::from_utf8(cached).map_err(|e| format!("缓存编码失败: {e}"));
    }
    cache::rate_limit();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("myAgent-research/1.0")
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("HTTP 请求失败: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {} 调用 `{url}` 失败", resp.status().as_u16()));
    }
    let text = resp
        .text()
        .await
        .map_err(|e| format!("读 body 失败: {e}"))?;
    cache::put(url.to_string(), text.as_bytes().to_vec());
    Ok(text)
}
