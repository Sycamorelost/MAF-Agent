//! 内置记忆工具的 function-calling 定义(统一记忆系统 / v49)。
//!
//! 查询类与「低风险写入」放在只读组(免审批);删除类放在写入组(需审批)。
//! 记忆工具不受 `tools_enabled` 总开关影响,但仍受审批策略约束。

use serde_json::json;

use super::tool;
use crate::provider::ToolDef;

pub fn readonly_memory_defs() -> Vec<ToolDef> {
    vec![
        tool(
            "memory_search",
            "检索长期记忆(会话 + 项目 + 全局三层)。query 为关键词;scope 可限定 session/project/global。返回条目 id/title/content/status,写入/提升时用 id。",
            json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "关键词(空 = 列出最近条目)" },
                    "scope": { "type": "string", "enum": ["session", "project", "global"], "description": "限定作用域,缺省三层都查" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "description": "返回上限,默认 20" }
                }
            }),
        ),
        tool(
            "memory_list",
            "列出长期记忆条目(默认三层、active + candidate),可按 scope 限定。",
            json!({
                "type": "object",
                "properties": {
                    "scope": { "type": "string", "enum": ["session", "project", "global"] },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100 }
                }
            }),
        ),
        tool(
            "memory_upsert",
            "写入一条长期记忆(按 title+content 去重)。scope 缺省 session;project/global 默认进候选,待用户确认。技术栈/命令/目录约定用 project,长期偏好用 global。",
            json!({
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": "短标题(≤20 字)" },
                    "content": { "type": "string", "description": "条目正文,一行说清" },
                    "kind": { "type": "string", "enum": ["fact", "preference", "decision", "term", "todo", "doc", "material", "custom"], "description": "缺省 fact" },
                    "scope": { "type": "string", "enum": ["session", "project", "global"], "description": "缺省 session" },
                    "owner_id": { "type": "string", "description": "跨会话/跨项目写入时显式指定项目 id;会话缺省当前会话" },
                    "pinned": { "type": "boolean", "description": "锁定后注入时永不裁剪" }
                },
                "required": ["title", "content"]
            }),
        ),
        tool(
            "memory_relation_upsert",
            "写入记忆实体关系(知识图谱边),按 (from,to,type) 去重。",
            json!({
                "type": "object",
                "properties": {
                    "from": { "type": "string", "description": "起点实体名" },
                    "to": { "type": "string", "description": "终点实体名" },
                    "relation_type": { "type": "string", "description": "关系类型,缺省 related_to" },
                    "scope": { "type": "string", "enum": ["session", "project", "global"] }
                },
                "required": ["from", "to"]
            }),
        ),
        tool(
            "memory_promote",
            "把条目提升到更高作用域(会话 → 项目 → 全局),保留来源会话。",
            json!({
                "type": "object",
                "properties": {
                    "id": { "type": "integer", "description": "条目 id(来自 memory_search)" },
                    "scope": { "type": "string", "enum": ["project", "global"], "description": "目标作用域" },
                    "owner_id": { "type": "string", "description": "目标项目 id(scope=project 时缺省当前项目)" }
                },
                "required": ["id", "scope"]
            }),
        ),
    ]
}

pub fn write_memory_defs() -> Vec<ToolDef> {
    vec![tool(
        "memory_delete",
        "删除一条长期记忆(需审批)。仅删除指定 id,不触碰同作用域其他条目。",
        json!({
            "type": "object",
            "properties": {
                "id": { "type": "integer", "description": "条目 id" }
            },
            "required": ["id"]
        }),
    )]
}

/// 记忆工具全集(不受工具总开关影响,去重后追加)。
pub fn memory_tool_defs() -> Vec<ToolDef> {
    let mut out = readonly_memory_defs();
    out.extend(write_memory_defs());
    out
}
