//! `novel_project` schema：创作项目的 init / load / save / export / import / audit / scan。

use serde_json::json;

use super::tool;
use crate::provider::ToolDef;

pub fn novel_project_tool_def() -> ToolDef {
    tool(
        "novel_project",
        "创作项目管理：在工作区维护 `.novel/project.json`（人物卡 / 关系 / 世界观 / 大纲 / 章节 / 伏笔 / 文风卡）。action 可选：init（传 title）/ load / save（传 payload）/ list / export / import（传 json）/ audit / ngram（传 text）。文件落盘时自动创建 `.novel/` 目录。",
        json!({
            "type": "object",
            "properties": {
                "action": {
                    "type": "string",
                    "enum": ["init", "load", "save", "list", "export", "import", "audit", "ngram"]
                },
                "title": { "type": "string", "description": "init 时的项目标题" },
                "payload": { "description": "save 时的项目 JSON（NovelProject 结构）" },
                "json": { "type": "string", "description": "import 时的项目 JSON 字符串" },
                "text": { "type": "string", "description": "ngram 时要比对的正文" },
                "chapter_index": { "type": "integer", "minimum": 0, "description": "可选，audit 时只审计某一章" }
            },
            "required": ["action"]
        }),
    )
}
