//! 内置角色权限、自定义工具交集与子代理系统提示。

use crate::mcp::tool_spec::builtin_tool_defs;
use crate::provider::ToolDef;

use super::custom::AgentDefinition;
use super::{AgentSpawn, Role};

pub(crate) fn tool_allowed(role: Role, name: &str) -> bool {
    if matches!(
        name,
        "delegate" | "spawn_agents" | "agent_status" | "agent_worktree"
    ) {
        return false;
    }
    let readonly = matches!(
        name,
        "fs_read"
            | "fs_grep"
            | "fs_list"
            | "file_extract"
            | "zip_list"
            | "get_now"
            | "task_output"
            | "code_map"
            | "code_search"
    ) || (name.starts_with("doc_") && name != "doc_generate")
        || name.starts_with("sys_");
    match role {
        Role::Explorer => readonly,
        Role::Reviewer => readonly || name == "test_run",
        Role::Worker => {
            readonly
                || matches!(
                    name,
                    "fs_write"
                        | "fs_edit"
                        | "fs_edit_many"
                        | "fs_write_begin"
                        | "fs_write_chunk"
                        | "fs_write_finish"
                        | "fs_delete"
                        | "test_run"
                        | "shell_exec"
                )
        }
    }
}

pub(crate) fn tools_for(role: Role) -> Vec<ToolDef> {
    builtin_tool_defs()
        .into_iter()
        .filter(|def| tool_allowed(role, &def.function.name))
        .collect()
}

pub(crate) fn tools_for_spawn(spec: &AgentSpawn) -> Vec<ToolDef> {
    let requested = spec.definition.as_ref().and_then(|d| d.tools.as_ref());
    tools_for(spec.role)
        .into_iter()
        .filter(|def| requested.is_none_or(|tools| tools.contains(&def.function.name)))
        .collect()
}

pub(crate) fn spawn_tool_allowed(spec: &AgentSpawn, name: &str) -> bool {
    tool_allowed(spec.role, name)
        && spec
            .definition
            .as_ref()
            .and_then(|d| d.tools.as_ref())
            .is_none_or(|tools| tools.iter().any(|allowed| allowed == name))
}

pub(crate) fn system_prompt(spec: &AgentSpawn, worktree: Option<&str>) -> String {
    let role_rule = match spec.role {
        Role::Explorer => "你是只读探索子代理。定位事实、代码与证据，不修改任何文件。",
        Role::Worker => "你是执行子代理。只完成分配的实现与验证，不扩大需求，不再次委派。",
        Role::Reviewer => {
            "你是只读审查子代理。检查实现、运行允许的测试并报告可复现问题，不修改文件。"
        }
    };
    let custom = spec
        .definition
        .as_ref()
        .map(AgentDefinition::prompt)
        .unwrap_or_default();
    let isolation = worktree
        .map(|path| {
            format!("\n你在 git worktree `{path}` 中工作；所有相对路径与命令 cwd 均由后端强制落在该目录，完成后由主代理显式合并或丢弃。")
        })
        .unwrap_or_default();
    format!(
        "{role_rule}\n{custom}\n允许的写 scope：{}。Worker 的文件工具不得越过 scope，非隔离 Worker 失败时后端按最早备份回滚实际改动；shell_exec 仍须逐次审批。{isolation}\n独立完成任务，过程正文不是结果。最终只输出一个 JSON 回执，可带 ```json 围栏，字段为 status(completed/partial/failed)、summary、files[]、artifacts[]、issues[]、tests(string|null)。失败时必须列出实际已修改文件与原因，tests 未执行为 null。禁止调用 delegate、spawn_agents、agent_status、agent_worktree。",
        if spec.scope.is_empty() {
            "未声明".into()
        } else {
            spec.scope.join(", ")
        }
    )
}
