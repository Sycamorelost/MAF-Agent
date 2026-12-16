//! 文献检索与引用核验（S3 科学科研专项）。
//!
//! 只做"检索 + 元数据 + 摘要 + DOI 核验"四层：
//! - 三个源：arXiv（Atom）、PubMed（E-utilities）、Semantic Scholar（Graph）；
//! - 每次请求自动限速 + 内存 TTL 缓存（15 分钟）；
//! - 引用核验：用户给一条引用（标题/作者/年份/DOI），工具去 Crossref 拉元数据比对，
//!   失败时标「未核验」，绝不自动瞎编。

pub(crate) mod cache;
mod crossref;
pub(crate) mod sources;
pub(crate) mod verify;

use serde::{Deserialize, Serialize};

/// 文献来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Source {
    #[default]
    Arxiv,
    Pubmed,
    SemanticScholar,
}

/// 检索或核验返回的单篇条目。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Entry {
    pub(crate) source: Source,
    pub(crate) title: String,
    pub(crate) authors: Vec<String>,
    pub(crate) year: Option<i32>,
    pub(crate) abstract_: String,
    pub(crate) doi: Option<String>,
    pub(crate) url: Option<String>,
}
