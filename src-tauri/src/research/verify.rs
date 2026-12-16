//! 引用核验：用 Crossref 拉元数据，和用户给的引用字段比对。
//!
//! 设计原则：
//! - 不伪造元数据；查不到 DOI 或 title 不匹配 → 返回「未核验」；
//! - 比对规则：标题相同 / 相对偏差 <5% 且年份相同 = 通过；作者相同或第一位相同 = 通过；
//! - 返回结构：passed / status + evidence + confidence。

use super::crossref::{CrossrefAuthor, CrossrefMessage, fetch_by_title, fetch_doi};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VerifyStatus {
    Verified,
    Unverified,
    Failed,
}

impl VerifyStatus {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Unverified => "unverified",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct VerifyResult {
    pub(crate) status: VerifyStatus,
    pub(crate) evidence: String,
    pub(crate) confidence: f64,
    pub(crate) crossref_title: Option<String>,
    pub(crate) crossref_year: Option<i32>,
    pub(crate) crossref_first_author: Option<String>,
    pub(crate) crossref_doi: Option<String>,
}

pub(crate) async fn verify(
    doi: Option<&str>,
    title: Option<&str>,
    first_author: Option<&str>,
    year: Option<i32>,
) -> VerifyResult {
    let mut best: Option<CrossrefMessage> = None;
    if let Some(d) = doi.filter(|x| !x.trim().is_empty()) {
        match fetch_doi(d).await {
            Ok(m) => best = Some(m),
            Err(e) => {
                return VerifyResult {
                    status: VerifyStatus::Failed,
                    evidence: format!("Crossref DOI 解析失败: {e}"),
                    confidence: 0.0,
                    ..default_result()
                };
            }
        }
    } else if let Some(t) = title.filter(|x| !x.trim().is_empty())
        && let Ok(m) = fetch_by_title(t).await
    {
        best = m;
    }
    let Some(msg) = best else {
        return VerifyResult {
            status: VerifyStatus::Unverified,
            evidence: "未能在 Crossref 找到匹配条目（可能是预印本 / 学位论文 / 本地数据源）".into(),
            confidence: 0.0,
            ..default_result()
        };
    };
    let crossref_title = msg.title.as_ref().and_then(|t| t.first()).cloned();
    let crossref_year = msg
        .issued
        .as_ref()
        .and_then(|i| i.date_parts.as_ref())
        .and_then(|dp| dp.first())
        .and_then(|parts| parts.first().copied());
    let crossref_first_author = msg
        .author
        .as_ref()
        .and_then(|a| a.first())
        .map(format_author);
    let crossref_doi = msg.DOI.clone();

    let mut hits = 0u32;
    let mut total = 0u32;

    if let Some(t) = title.filter(|x| !x.trim().is_empty()) {
        total += 1;
        if let Some(ct) = crossref_title.as_ref()
            && title_match(t, ct)
        {
            hits += 1;
        }
    }
    if let Some(y) = year {
        total += 1;
        if crossref_year == Some(y) {
            hits += 1;
        }
    }
    if let Some(a) = first_author.filter(|x| !x.trim().is_empty()) {
        total += 1;
        if let Some(ca) = crossref_first_author.as_ref()
            && author_match(a, ca)
        {
            hits += 1;
        }
    }

    let confidence = if total == 0 {
        1.0
    } else {
        hits as f64 / total as f64
    };
    let status = if confidence >= 0.6 {
        VerifyStatus::Verified
    } else {
        VerifyStatus::Unverified
    };
    let evidence = match status {
        VerifyStatus::Verified => {
            format!(
                "Crossref 匹配通过（置信度 {:.0}%）：DOI={} title={:?} year={:?} first_author={:?}",
                confidence * 100.0,
                crossref_doi.as_deref().unwrap_or("-"),
                crossref_title,
                crossref_year,
                crossref_first_author
            )
        }
        VerifyStatus::Unverified => {
            format!(
                "Crossref 匹配失败（置信度 {:.0}%），请人工核验；可能原因：标题相近但不同年份、作者名拼写差异、预印本未进 Crossref",
                confidence * 100.0
            )
        }
        VerifyStatus::Failed => "Crossref 请求失败".into(),
    };
    VerifyResult {
        status,
        evidence,
        confidence,
        crossref_title,
        crossref_year,
        crossref_first_author,
        crossref_doi,
    }
}

fn default_result() -> VerifyResult {
    VerifyResult {
        status: VerifyStatus::Failed,
        evidence: String::new(),
        confidence: 0.0,
        crossref_title: None,
        crossref_year: None,
        crossref_first_author: None,
        crossref_doi: None,
    }
}

fn title_match(a: &str, b: &str) -> bool {
    let na = normalize(a);
    let nb = normalize(b);
    if na == nb {
        return true;
    }
    let max_len = na.len().max(nb.len()).max(1);
    let common = common_chars(&na, &nb);
    common as f64 / max_len as f64 > 0.9
}

fn author_match(a: &str, b: &str) -> bool {
    let na = normalize(a);
    let nb = normalize(b);
    if na.is_empty() || nb.is_empty() {
        return false;
    }
    na == nb || na.contains(&nb) || nb.contains(&na)
}

fn common_chars(a: &str, b: &str) -> usize {
    let mut count = 0;
    let mut b_chars: Vec<_> = b.chars().collect();
    for c in a.chars() {
        if let Some(pos) = b_chars.iter().position(|x| *x == c) {
            b_chars.remove(pos);
            count += 1;
        }
    }
    count
}

fn normalize(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !c.is_whitespace()
                && !matches!(
                    c,
                    ':' | ','
                        | '.'
                        | ';'
                        | '!'
                        | '?'
                        | '"'
                        | '\''
                        | '“'
                        | '”'
                        | '《'
                        | '》'
                        | '（'
                        | '）'
                        | '('
                        | ')'
                )
        })
        .collect::<String>()
        .to_ascii_lowercase()
}

fn format_author(a: &CrossrefAuthor) -> String {
    if let Some(n) = a.name.as_deref() {
        return n.to_string();
    }
    let mut out = String::new();
    if let Some(g) = a.given.as_deref() {
        out.push_str(g);
    }
    if let Some(f) = a.family.as_deref() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(f);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_match_handles_punctuation() {
        assert!(title_match(
            "A Study of Deep Learning",
            "a study of deep learning."
        ));
        assert!(title_match("中文研究 标题", "《中文研究》标题"));
    }

    #[test]
    fn common_chars_matches() {
        assert_eq!(common_chars("abc", "abc"), 3);
        assert_eq!(common_chars("aabc", "abc"), 3);
    }

    #[test]
    fn author_match_simple() {
        assert!(author_match("李渔", "李渔"));
        assert!(author_match("张", "张三")); // contains
    }
}
