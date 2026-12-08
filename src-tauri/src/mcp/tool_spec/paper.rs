//! `paper_search` schema：文献检索 + 引用核验（S3-1 / S3-3）。

use serde_json::json;

use super::tool;
use crate::provider::ToolDef;

pub fn paper_search_tool_def() -> ToolDef {
    tool(
        "paper_search",
        "文献检索与引用核验：search（检索文献，source 可选 arxiv / pubmed / semantic_scholar / all）/ verify（引用核验，给 doi 或 title+author+year 组合，成功标 verified、失败标 unverified）。每次请求自动限速 + 内存 15 分钟缓存；Semantic Scholar 免费版未强制限频但也会降速调用。",
        json!({
            "type": "object",
            "properties": {
                "action": {
                    "type": "string",
                    "enum": ["search", "verify"]
                },
                "query": { "type": "string", "description": "search 时的检索词" },
                "source": {
                    "type": "string",
                    "enum": ["arxiv", "pubmed", "semantic_scholar", "all"],
                    "description": "search 时的来源，默认 all"
                },
                "limit": { "type": "integer", "minimum": 1, "maximum": 50, "description": "每源返回条数，默认 10" },
                "doi": { "type": "string", "description": "verify 时的 DOI（优先）" },
                "title": { "type": "string", "description": "verify 时的标题（无 DOI 时用）" },
                "first_author": { "type": "string", "description": "verify 时的第一作者（可选）" },
                "year": { "type": "integer", "description": "verify 时的年份（可选）" }
            },
            "required": ["action"]
        }),
    )
}
