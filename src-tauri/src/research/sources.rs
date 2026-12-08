//! 三个文献源的最小实现：arXiv Atom、PubMed E-utilities、Semantic Scholar Graph。
//!
//! 每个函数签名：`async fn search(q: &str, limit: usize) -> Result<Vec<Entry>, String>`。
//! HTTP client 统一复用 reqwest::Client；请求前先走 cache + rate_limit，失败返回字符串错误。

use std::time::Duration;

use reqwest::Client;
use serde::Deserialize;

use super::{Entry, Source, cache};

const USER_AGENT: &str = "myAgent-research/1.0 (https://github.com)";
const TIMEOUT: Duration = Duration::from_secs(20);

fn client() -> Client {
    Client::builder()
        .timeout(TIMEOUT)
        .user_agent(USER_AGENT)
        .build()
        .unwrap_or_else(|_| Client::new())
}

pub(crate) async fn search(
    source: Source,
    query: &str,
    limit: usize,
) -> Result<Vec<Entry>, String> {
    if query.trim().is_empty() {
        return Err("query 不能为空".into());
    }
    let n = limit.clamp(1, 50);
    match source {
        Source::Arxiv => search_arxiv(query, n).await,
        Source::Pubmed => search_pubmed(query, n).await,
        Source::SemanticScholar => search_semantic(query, n).await,
    }
}

async fn fetch_cached(url: &str) -> Result<String, String> {
    if let Some(cached) = cache::get(url) {
        return String::from_utf8(cached).map_err(|e| format!("缓存编码失败: {e}"));
    }
    cache::rate_limit();
    let resp = client()
        .get(url)
        .send()
        .await
        .map_err(|e| format!("HTTP 请求失败: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("HTTP {} 调用 `{url}` 失败", status.as_u16()));
    }
    let text = resp
        .text()
        .await
        .map_err(|e| format!("读 body 失败: {e}"))?;
    cache::put(url.to_string(), text.as_bytes().to_vec());
    Ok(text)
}

// ---------- arXiv ----------

async fn search_arxiv(query: &str, limit: usize) -> Result<Vec<Entry>, String> {
    let q = url_encode(query);
    let url = format!(
        "http://export.arxiv.org/api/query?search_query=all:{q}&start=0&max_results={limit}"
    );
    let text = fetch_cached(&url).await?;
    parse_arxiv(&text)
}

fn parse_arxiv(xml: &str) -> Result<Vec<Entry>, String> {
    let mut out = Vec::new();
    let feed =
        roxmltree::Document::parse(xml).map_err(|e| format!("arXiv Atom XML 解析失败: {e}"))?;
    let ns = |tag: &str| format!("{{http://www.w3.org/2005/Atom}}{tag}");
    for entry in feed
        .root()
        .descendants()
        .filter(|n| n.tag_name().name() == "entry")
    {
        let title = text_or_empty(entry, &ns("title"));
        let abstract_ = text_or_empty(entry, &ns("summary"));
        let published = text_or_empty(entry, &ns("published"));
        let year = published
            .chars()
            .collect::<Vec<_>>()
            .iter()
            .take(4)
            .collect::<String>()
            .parse()
            .ok();
        let url = text_or_empty(entry, &ns("id")).into();
        let doi = entry
            .descendants()
            .find(|n| n.tag_name().name() == "doi")
            .and_then(|n| n.text())
            .map(|s| s.trim().to_string());
        let authors: Vec<String> = entry
            .descendants()
            .filter(|n| n.tag_name().name() == "name")
            .filter_map(|n| n.text().map(|s| s.trim().to_string()))
            .collect();
        out.push(Entry {
            source: Source::Arxiv,
            title,
            authors,
            year,
            abstract_,
            doi,
            url,
        });
    }
    Ok(out)
}

fn text_or_empty<'a>(node: roxmltree::Node<'a, 'a>, tag: &str) -> String {
    node.descendants()
        .find(|n| n.tag_name().namespace() == tag.split('}').next().unwrap().strip_prefix('{'))
        .and_then(|n| n.text())
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

// ---------- PubMed ----------

#[derive(Debug, Deserialize)]
struct EsIdList {
    idlist: Vec<String>,
}
#[derive(Debug, Deserialize)]
struct EsSearch {
    esearchresult: EsIdList,
}
#[derive(Debug, Deserialize)]
struct EsummaryDoc {
    #[serde(rename = "PubDate")]
    pub_date: Option<String>,
    #[serde(rename = "Title")]
    title: Option<String>,
    #[serde(rename = "Authors")]
    authors: Option<Vec<EsAuthor>>,
    #[serde(rename = "Abstract")]
    abstract_: Option<String>,
    #[serde(rename = "ArticleIds")]
    article_ids: Option<Vec<EsArticleId>>,
}
#[derive(Debug, Deserialize)]
struct EsAuthor {
    #[serde(rename = "Name")]
    name: Option<String>,
}
#[derive(Debug, Deserialize)]
struct EsArticleId {
    #[serde(rename = "IdType")]
    id_type: Option<String>,
    #[serde(rename = "Value")]
    value: Option<String>,
}
#[derive(Debug, Deserialize)]
struct Esummary {
    result: std::collections::HashMap<String, EsummaryDoc>,
}

async fn search_pubmed(query: &str, limit: usize) -> Result<Vec<Entry>, String> {
    let q = url_encode(query);
    let search_url = format!(
        "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esearch.fcgi?db=pubmed&term={q}&retmax={limit}&retmode=json"
    );
    let search_text = fetch_cached(&search_url).await?;
    let ids: Vec<String> = serde_json::from_str::<EsSearch>(&search_text)
        .map_err(|e| format!("PubMed esearch 解析失败: {e}"))?
        .esearchresult
        .idlist;
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let ids_joined = ids.join(",");
    let summary_url = format!(
        "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esummary.fcgi?db=pubmed&id={ids_joined}&retmode=json"
    );
    let summary_text = fetch_cached(&summary_url).await?;
    let parsed: Esummary = serde_json::from_str(&summary_text)
        .map_err(|e| format!("PubMed esummary 解析失败: {e}"))?;
    let mut out = Vec::new();
    for (id, doc) in &parsed.result {
        if id == "uids" {
            continue;
        }
        let doi = doc
            .article_ids
            .as_ref()
            .and_then(|ids| ids.iter().find(|i| i.id_type.as_deref() == Some("doi")))
            .and_then(|i| i.value.clone());
        let year = doc.pub_date.as_deref().and_then(|s| {
            s.chars()
                .collect::<Vec<_>>()
                .iter()
                .take(4)
                .collect::<String>()
                .parse::<i32>()
                .ok()
        });
        out.push(Entry {
            source: Source::Pubmed,
            title: doc.title.clone().unwrap_or_default(),
            authors: doc
                .authors
                .as_ref()
                .map(|a| a.iter().filter_map(|x| x.name.clone()).collect())
                .unwrap_or_default(),
            year,
            abstract_: doc.abstract_.clone().unwrap_or_default(),
            doi,
            url: Some(format!("https://pubmed.ncbi.nlm.nih.gov/{id}/")),
        });
    }
    Ok(out)
}

// ---------- Semantic Scholar ----------

#[derive(Debug, Deserialize)]
struct S2Author {
    name: Option<String>,
}
#[derive(Debug, Deserialize)]
#[allow(non_snake_case)]
struct S2ExternalIds {
    DOI: Option<String>,
}
#[derive(Debug, Deserialize)]
#[allow(non_snake_case)]
struct S2Paper {
    title: Option<String>,
    year: Option<i32>,
    authors: Option<Vec<S2Author>>,
    abstract_: Option<String>,
    externalIds: Option<S2ExternalIds>,
    url: Option<String>,
}
#[derive(Debug, Deserialize)]
struct S2Response {
    data: Option<Vec<S2Paper>>,
}

async fn search_semantic(query: &str, limit: usize) -> Result<Vec<Entry>, String> {
    let q = url_encode(query);
    let url = format!(
        "https://api.semanticscholar.org/graph/v1/paper/search?query={q}&limit={limit}&fields=title,year,authors,abstract,externalIds,url"
    );
    let text = fetch_cached(&url).await?;
    let resp: S2Response =
        serde_json::from_str(&text).map_err(|e| format!("Semantic Scholar 解析失败: {e}"))?;
    let data = resp.data.unwrap_or_default();
    let mut out = Vec::new();
    for p in data {
        out.push(Entry {
            source: Source::SemanticScholar,
            title: p.title.unwrap_or_default(),
            authors: p
                .authors
                .map(|a| a.into_iter().filter_map(|x| x.name).collect())
                .unwrap_or_default(),
            year: p.year,
            abstract_: p.abstract_.unwrap_or_default(),
            doi: p.externalIds.and_then(|e| e.DOI),
            url: p.url,
        });
    }
    Ok(out)
}

fn url_encode(s: &str) -> String {
    // 轻量：只编码空格、+、&、=、#、?，够这几个 REST 用
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            ' ' => out.push_str("%20"),
            '+' => out.push_str("%2B"),
            '&' => out.push_str("%26"),
            '=' => out.push_str("%3D"),
            '#' => out.push_str("%23"),
            '?' => out.push_str("%3F"),
            c if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' || c == '~' => {
                out.push(c);
            }
            c => {
                let bytes = c.to_string().as_bytes().to_vec();
                for b in bytes {
                    out.push_str(&format!("%{:02X}", b));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_encode_handles_space_and_utf8() {
        let e = url_encode("机器学习 survey");
        assert!(e.contains("%20survey"));
    }
}
