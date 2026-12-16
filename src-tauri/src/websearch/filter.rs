//! 检索结果质量门(P0-2):域名黑名单、答案页降级、相关性、去重与权威性排序。
//!
//! 背景:把「题干 + 选项」原样送进搜索引擎时,最匹配的文档是题库站的「参考答案」页。
//! 这类页面只给结论、不给推导,既不可证伪也无法作为依据。这里用确定性规则先把它们
//! 挡在证据池外,再按权威性排序,保证进入上下文的来源是「可核验的」。
//!
//! 全部规则是纯字符串判定,不依赖模型,便于单测与回归。

use std::collections::{HashMap, HashSet};

use super::RawSearchResult;

/// 题库/答案聚合站:只给结论不给推导,默认不进入证据池(集中在此处调整)。
const BLOCKED_DOMAINS: &[&str] = &[
    "gcyfs.cn",
    "yixue99.com",
    "zgjfks.com",
    "hqw.com",
    "freekaoyan.com",
];

/// 答案页特征:标题或摘要前段命中即视为「结论型来源」。
const ANSWER_MARKS: &[&str] = &[
    "【答案】",
    "参考答案",
    "正确答案",
    "标准答案",
    "答案解析",
    "答案：",
    "答案:",
];

/// 权威域:教育/官方/百科/期刊/高校/课程平台。
const AUTHORITATIVE: &[&str] = &[
    ".edu.cn",
    ".edu.",
    ".gov.cn",
    ".gov.",
    ".ac.cn",
    "wikipedia.org",
    "baike.baidu.com",
    "cnki.net",
    "wanfangdata.com.cn",
    "arxiv.org",
    "ieee.org",
    "sciencedirect.com",
    "nature.com",
    "science.org",
    "icourse163.org",
    "xuetangx.com",
    "openstax.org",
];

/// 低权域:问答/文库/内容农场(可作线索,不作依据)。
const LOW_QUALITY: &[&str] = &[
    "zhidao.baidu.com",
    "wenku.baidu.com",
    "docin.com",
    "doc88.com",
    "360doc.com",
    "baijiahao.baidu.com",
    "toutiao.com",
];

/// 社区/博客:观点为主,权威性居中偏下。
const COMMUNITY: &[&str] = &[
    "zhihu.com",
    "csdn.net",
    "cnblogs.com",
    "jianshu.com",
    "tieba.baidu.com",
    "douban.com",
];

/// 检索式里的通用词:不参与相关性判定(否则每条结果都「命中」)。
const GENERIC_TERMS: &[&str] = &[
    "定义",
    "原理",
    "区别",
    "联系",
    "关系",
    "推导",
    "条件",
    "最新",
    "教程",
    "介绍",
    "是什么",
    "怎么",
    "如何",
];

/// 每个域名最多保留的条数。
const PER_HOST_LIMIT: usize = 2;

/// 取 URL 的主机名(小写、去 www、去端口与 userinfo)。
pub(crate) fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let host = authority.split(':').next().unwrap_or("");
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let mut host = host.as_str();
    while let Some(rest) = host.strip_prefix("www.") {
        host = rest;
    }
    host.to_string()
}

/// URL 规范化:去 fragment、去跟踪参数、去尾部斜杠,用于跨检索式合并去重。
pub(crate) fn normalize_url(url: &str) -> String {
    let base = url.split('#').next().unwrap_or("").trim();
    let (head, query) = match base.split_once('?') {
        Some((h, q)) => (h, Some(q)),
        None => (base, None),
    };
    let kept: Vec<&str> = query
        .map(|q| {
            q.split('&')
                .filter(|p| {
                    let k = p.split('=').next().unwrap_or("").to_ascii_lowercase();
                    !(k.starts_with("utm_")
                        || k == "from"
                        || k == "spm"
                        || k == "src"
                        || k == "ref"
                        || k == "share_token")
                })
                .collect()
        })
        .unwrap_or_default();
    let mut out = head.trim_end_matches('/').to_ascii_lowercase();
    if !kept.is_empty() {
        out.push('?');
        out.push_str(&kept.join("&"));
    }
    out
}

fn is_blocked(host: &str) -> bool {
    BLOCKED_DOMAINS
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

/// 是否「只给答案、不给推导」的结论型页面。
pub(crate) fn is_answer_page(title: &str, snippet: &str) -> bool {
    let head: String = snippet.chars().take(160).collect();
    ANSWER_MARKS
        .iter()
        .any(|m| title.contains(m) || head.contains(m))
}

/// 证据类型:原理 / 事实 / 结论 / 观点(注入时直接展示给模型)。
pub(crate) fn evidence_kind(title: &str, snippet: &str) -> &'static str {
    if is_answer_page(title, snippet) {
        return "结论";
    }
    let text = format!("{title} {snippet}");
    const PRINCIPLE: [&str; 8] = [
        "原理", "定义", "定理", "推导", "证明", "公式", "机制", "实验",
    ];
    if PRINCIPLE.iter().any(|k| text.contains(k)) {
        return "原理";
    }
    const FACT: [&str; 6] = ["数据", "统计", "报告", "调查", "发布", "截至"];
    if FACT.iter().any(|k| text.contains(k)) {
        return "事实";
    }
    "观点"
}

fn authority(host: &str) -> i32 {
    if AUTHORITATIVE.iter().any(|d| host.contains(d)) {
        2
    } else if LOW_QUALITY.iter().any(|d| host.contains(d)) {
        -2
    } else if COMMUNITY.iter().any(|d| host.contains(d)) {
        -1
    } else {
        0
    }
}

/// 检索式 → 参与相关性判定的关键词(去掉通用词与单字噪音)。
fn relevance_terms(query: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for term in query.split(|c: char| c.is_whitespace() || "，,、；;：:？?!！。.".contains(c))
    {
        let t = term.trim_matches(|c: char| !c.is_alphanumeric() && c != '-');
        if t.chars().count() < 2 || GENERIC_TERMS.contains(&t) {
            continue;
        }
        if !out.iter().any(|x| x == t) {
            out.push(t.to_string());
        }
    }
    out
}

fn passes_relevance(title: &str, snippet: &str, terms: &[String]) -> bool {
    if terms.is_empty() {
        return true;
    }
    let text = format!("{title} {snippet}").to_lowercase();
    let matched = terms
        .iter()
        .filter(|t| text.contains(&t.to_lowercase()))
        .count();
    if terms.len() <= 2 {
        matched >= 1
    } else {
        matched * 2 >= terms.len()
    }
}

fn accept(
    r: &RawSearchResult,
    seen: &mut HashSet<String>,
    per_host: &mut HashMap<String, usize>,
) -> bool {
    let key = normalize_url(&r.url);
    if key.is_empty() || !seen.insert(key) {
        return false;
    }
    let host = host_of(&r.url);
    let count = per_host.entry(host).or_insert(0);
    if *count >= PER_HOST_LIMIT {
        return false;
    }
    *count += 1;
    true
}

/// 质量门主入口:过滤 → 按权威性稳定排序 → URL/同域去重 → 截断。
///
/// 结论型(答案页)来源只在可靠来源不足 2 条时补 1 条,作为「待验证线索」。
pub(crate) fn apply(raws: Vec<RawSearchResult>, query: &str, limit: usize) -> Vec<RawSearchResult> {
    let terms = relevance_terms(query);
    let mut quality: Vec<(i32, usize, RawSearchResult)> = Vec::new();
    let mut clues: Vec<(i32, usize, RawSearchResult)> = Vec::new();
    for (idx, r) in raws.into_iter().enumerate() {
        let host = host_of(&r.url);
        if host.is_empty() || is_blocked(&host) || !passes_relevance(&r.title, &r.snippet, &terms) {
            continue;
        }
        let score = authority(&host);
        if is_answer_page(&r.title, &r.snippet) {
            clues.push((score - 20, idx, r));
        } else {
            quality.push((score, idx, r));
        }
    }
    // 同分保持引擎原始顺序(稳定),避免过滤后排序看起来像「抖动」
    let by_score = |a: &(i32, usize, RawSearchResult), b: &(i32, usize, RawSearchResult)| {
        b.0.cmp(&a.0).then(a.1.cmp(&b.1))
    };
    quality.sort_by(by_score);
    clues.sort_by(by_score);

    let mut out: Vec<RawSearchResult> = Vec::new();
    let mut seen = HashSet::new();
    let mut per_host = HashMap::new();
    for (_, _, r) in quality {
        if out.len() >= limit {
            break;
        }
        if accept(&r, &mut seen, &mut per_host) {
            out.push(r);
        }
    }
    if out.len() < 2 {
        for (_, _, r) in clues {
            if out.len() >= limit || out.len() >= 2 {
                break;
            }
            if accept(&r, &mut seen, &mut per_host) {
                out.push(r);
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "filter_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "filter_props.rs"]
mod props;
