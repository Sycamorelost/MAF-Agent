//! `paper_search` 工具实现（S3-1 / S3-3）。

use serde_json::Value;

use crate::research::verify as research_verify;
use crate::research::{self, Source};

pub(crate) async fn exec(args: &Value, _session_id: Option<&str>) -> (String, bool) {
    let action = args
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    match action.as_str() {
        "search" => run_search(args).await,
        "verify" => run_verify(args).await,
        other => (
            format!(
                "[paper_search] status=rejected\n[error] 不支持的 action `{other}`；可选 search / verify"
            ),
            false,
        ),
    }
}

async fn run_search(args: &Value) -> (String, bool) {
    let Some(query) = args
        .get("query")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return (
            "[paper_search] action=search status=failed\n[error] 需要 query".into(),
            false,
        );
    };
    let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(10) as usize;
    let source_str = args
        .get("source")
        .and_then(Value::as_str)
        .map(str::trim)
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "all".into());
    let sources = match source_str.as_str() {
        "arxiv" => vec![Source::Arxiv],
        "pubmed" => vec![Source::Pubmed],
        "semantic_scholar" | "semantic" => vec![Source::SemanticScholar],
        "all" => vec![Source::Arxiv, Source::Pubmed, Source::SemanticScholar],
        other => {
            return (
                format!(
                    "[paper_search] action=search status=failed\n[error] 未知 source `{other}`"
                ),
                false,
            );
        }
    };

    let mut out = String::new();
    out.push_str(&format!(
        "[paper_search] action=search status=ok\nquery={query} limit={limit} sources={:?}\n",
        sources
            .iter()
            .map(|s| format!("{:?}", s))
            .collect::<Vec<_>>()
    ));
    let mut total = 0usize;
    let mut first_error: Option<String> = None;
    for source in sources {
        match research::sources::search(source, query, limit).await {
            Ok(entries) => {
                out.push_str(&format!(
                    "[source] {:?} returned {} entries\n",
                    source,
                    entries.len()
                ));
                for (i, e) in entries.iter().enumerate() {
                    out.push_str(&format!(
                        "{}. {:?}\n   title={}\n   authors={:?}\n   year={:?}\n   doi={:?}\n   url={:?}\n",
                        total + i + 1,
                        source,
                        e.title,
                        e.authors,
                        e.year,
                        e.doi,
                        e.url,
                    ));
                }
                total += entries.len();
            }
            Err(e) => {
                out.push_str(&format!("[source] {:?} 失败: {e}\n", source));
                if first_error.is_none() {
                    first_error = Some(e);
                }
            }
        }
    }
    if total == 0 {
        (
            format!(
                "[paper_search] action=search status=failed\n[error] 所有源都未返回条目: {:?}",
                first_error
            ),
            false,
        )
    } else {
        out.push_str(&format!("total_entries={total}\n"));
        (out, true)
    }
}

async fn run_verify(args: &Value) -> (String, bool) {
    let doi = args
        .get("doi")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string());
    let title = args
        .get("title")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string());
    let first_author = args
        .get("first_author")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string());
    let year = args.get("year").and_then(Value::as_i64).map(|y| y as i32);

    if doi.is_none() && title.is_none() {
        return (
            "[paper_search] action=verify status=failed\n[error] 需要 doi 或 title".into(),
            false,
        );
    }
    let result = research_verify::verify(
        doi.as_deref(),
        title.as_deref(),
        first_author.as_deref(),
        year,
    )
    .await;
    let ok = result.status == research_verify::VerifyStatus::Verified;
    let mut out = format!(
        "[paper_search] action=verify status={}\nconfidence={:.0}%\n",
        result.status.as_str(),
        result.confidence * 100.0
    );
    out.push_str(&format!("evidence={}\n", result.evidence));
    out.push_str(&format!(
        "crossref: title={:?} year={:?} first_author={:?} doi={:?}\n",
        result.crossref_title,
        result.crossref_year,
        result.crossref_first_author,
        result.crossref_doi,
    ));
    (out, ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn verify_handles_missing_args() {
        let (out, ok) = exec(&Value::Null, None).await;
        assert!(!ok);
        assert!(out.contains("不支持"));
        let (out2, ok2) = exec(&serde_json::json!({"action": "search"}), None).await;
        assert!(!ok2);
        assert!(out2.contains("需要 query"));
    }

    #[tokio::test]
    async fn verify_no_doi_no_title_rejected() {
        let (out, ok) = exec(&serde_json::json!({"action": "verify"}), None).await;
        assert!(!ok);
        assert!(out.contains("需要 doi 或 title"));
    }
}
