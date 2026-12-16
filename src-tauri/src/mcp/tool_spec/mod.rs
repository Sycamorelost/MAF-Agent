//! 内置工具的 function-calling 定义(单源)。
//!
//! 从 `commands::mcp_builtin_tools` 上提到 `mcp` 层:工具名单由 schema 定义派生,
//! `mcp::builtin`(执行/审批)与 `commands`(IPC 下发)共同依赖本模块,
//! 避免执行层反向依赖命令层。
//!
//! R4/D2:拆成「只读」与「写入」两组。只读工具默认随对话下发(开箱可用,
//! 长文档的 doc_search/doc_read 不再依赖工具总开关);写入/执行类工具需同时打开
//! 「工具总开关」与「内置工具」开关,避免默认就把 shell 暴露给模型。
//! 描述保持精简:工具定义每轮都会随请求下发,冗长描述会持续消耗 token 并拉高延迟。

use std::collections::HashSet;
use std::sync::LazyLock;

use crate::provider::{ToolDef, ToolFunctionDef};

mod creative;
mod debug;
mod decision;
mod docx_fields;
mod math;
mod media;
mod memory;
mod meta;
mod orchestration;
mod paper;
mod readonly;
mod test_run;
mod write;

pub fn readonly_tool_defs() -> Vec<ToolDef> {
    let mut defs = readonly::readonly_tool_defs();
    defs.push(decision::request_user_decision_def());
    defs.push(meta::skill_load_def());
    defs.extend(orchestration::readonly_orchestration_tool_defs());
    defs.extend(memory::readonly_memory_defs());
    defs
}

pub fn write_tool_defs() -> Vec<ToolDef> {
    let mut defs = write::write_tool_defs();
    defs.push(test_run::test_run_tool_def());
    defs.push(math::math_run_tool_def());
    defs.push(math::math_check_tool_def());
    defs.push(creative::novel_project_tool_def());
    defs.push(paper::paper_search_tool_def());
    defs.extend(orchestration::write_orchestration_tool_defs());
    defs.extend(memory::write_memory_defs());
    defs
}

/// 记忆工具全集:豁免 `tools_enabled` / `builtin_tools` 开关,由 `mcp_collect_tools`
/// 在提前返回前显式追加(按名字去重)。
pub fn memory_tool_defs() -> Vec<ToolDef> {
    memory::memory_tool_defs()
}

/// 全部内置工具名(只读 + 写入)。从 schema 定义单源派生,
/// 避免 `mcp::builtin` 再维护一份硬编码名单。
pub(crate) static ALL_BUILTIN_TOOL_NAMES: LazyLock<HashSet<String>> = LazyLock::new(|| {
    readonly_tool_defs()
        .into_iter()
        .chain(write_tool_defs())
        .map(|t| t.function.name)
        .collect()
});

/// 写入/执行类工具名(需审批)。从 `write_tool_defs` 派生。
pub(crate) static WRITE_TOOL_NAMES: LazyLock<HashSet<String>> = LazyLock::new(|| {
    write_tool_defs()
        .into_iter()
        .map(|t| t.function.name)
        .collect()
});

/// 全部内置工具定义(只读 + 写入)。供设置页展示与审计使用。
#[allow(dead_code)]
pub fn builtin_tool_defs() -> Vec<ToolDef> {
    let mut out = readonly_tool_defs();
    out.extend(write_tool_defs());
    out
}

/// 工具能力面(V50)。
///
/// `Chat` = 纯对话/联网/记忆/待办/决策/会话文档检索,不触碰本机;
/// `Local` = 读写本机文件、执行命令、系统快照、GUI、子代理、文档媒体生成。
/// 未登记的名字(外部 MCP、GUI 动作)一律按 `Local` 处理,chat 模式下统一拒绝。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    Chat,
    Local,
}

/// Chat 模式可用的内置工具(白名单):新增工具默认属于 Local,需显式加入才在 chat 下可见。
const CHAT_TOOLS: &[&str] = &[
    "get_now",
    "present",
    "request_user_decision",
    "todo_write",
    "todo_read",
    "skill_load",
    "skill_list",
    "tool_load",
    "web_search",
    "web_fetch",
    "doc_search",
    "doc_read",
    "doc_list",
    "memory_search",
    "memory_list",
    "memory_upsert",
    "memory_delete",
    "memory_relation_upsert",
    "memory_promote",
];

/// 工具能力面判定。白名单之外一律 Local(含外部 MCP 命名空间名与 GUI 工具)。
pub fn capability_of(name: &str) -> Capability {
    if CHAT_TOOLS.contains(&name) {
        Capability::Chat
    } else {
        Capability::Local
    }
}

/// Chat 模式工具面:从内置定义中按能力白名单过滤。调用方自行排序保证前缀稳定。
pub fn chat_tool_defs() -> Vec<ToolDef> {
    builtin_tool_defs()
        .into_iter()
        .filter(|d| capability_of(&d.function.name) == Capability::Chat)
        .collect()
}

/// 构造一个 OpenAI function-calling 工具定义。
pub(super) fn tool(name: &str, desc: &str, params: serde_json::Value) -> ToolDef {
    ToolDef {
        r#type: "function".into(),
        function: ToolFunctionDef {
            name: name.into(),
            description: Some(desc.into()),
            parameters: Some(params),
        },
    }
}

#[cfg(test)]
mod tests {
    /// 内置工具定义与 dispatcher 的 builtin 判定必须同名,否则模型调不到。
    #[test]
    fn docx_tools_share_official_strict_schema() {
        for def in super::write_tool_defs()
            .into_iter()
            .filter(|d| matches!(d.function.name.as_str(), "doc_generate" | "fs_export_docx"))
        {
            let params = def.function.parameters.expect("DOCX 工具必须有参数");
            assert!(params.pointer("/properties/official_strict").is_some());
            assert!(params.pointer("/properties/bibtex").is_some());
            assert!(params.pointer("/properties/dois").is_some());
            for field in [
                "copy_number",
                "recipient",
                "attachments",
                "cc",
                "print_date",
            ] {
                let path = format!("/properties/meta/properties/{field}");
                assert!(
                    params.pointer(&path).is_some(),
                    "{} 缺少 {field}",
                    def.function.name
                );
            }
        }
    }

    #[test]
    fn capability_splits_chat_from_local() {
        for name in [
            "fs_read",
            "shell_exec",
            "spawn_agents",
            "ui_click",
            "mcp__x__y",
        ] {
            assert_eq!(
                super::capability_of(name),
                super::Capability::Local,
                "{name} 接触本机,不应在 chat 模式可用"
            );
        }
        for name in [
            "get_now",
            "web_fetch",
            "todo_write",
            "memory_search",
            "tool_load",
        ] {
            assert_eq!(
                super::capability_of(name),
                super::Capability::Chat,
                "{name}"
            );
        }
        // chat 工具面必须全部是白名单内名字,且不含任何本机读写/执行类工具
        // (memory_upsert 等属于记忆写入,不是本机能力,允许在 chat 下出现)
        let defs = super::chat_tool_defs();
        assert!(!defs.is_empty());
        for d in &defs {
            assert_eq!(
                super::capability_of(&d.function.name),
                super::Capability::Chat
            );
        }
        for name in ["fs_write", "shell_exec", "spawn_agents", "design_check"] {
            assert!(
                !defs.iter().any(|d| d.function.name == name),
                "chat 工具面不应包含本机工具 {name}"
            );
        }
    }

    #[test]
    fn builtin_tool_names_match_dispatcher_whitelist() {
        let tools = super::builtin_tool_defs();
        assert!(!tools.is_empty());
        for t in tools {
            assert!(
                crate::mcp::dispatcher::is_builtin_tool(&t.function.name),
                "{} 未在 dispatcher 注册",
                t.function.name
            );
            assert_eq!(t.r#type, "function");
        }
    }
}
