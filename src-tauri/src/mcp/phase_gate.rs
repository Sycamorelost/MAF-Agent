//! A1:Task Mode 内的阶段闸门(planning → executing → verifying)。
//!
//! 阶段是任务级状态(V51 `tasks.phase`),由用户在任务总览页切换:
//! - `planning`:只读,禁止任何写入 / 执行 / GUI / 子代理工具;
//! - `executing`:全量(不做额外限制);
//! - `verifying`:只读 + 测试命令(测试命令属于写类,这里放行 execute 子集)。
//!
//! Chat 模式与旧任务(phase 为空)完全不受影响。

use crate::mcp::tool_spec::WRITE_TOOL_NAMES;

/// 返回拒绝原因;None = 允许执行。
pub(in crate::mcp) fn deny_reason(session_id: Option<&str>, tool_name: &str) -> Option<String> {
    if !is_write_or_exec(tool_name) {
        return None;
    }
    if crate::db::sessions::resolve_mode(session_id) != "task" {
        return None;
    }
    let phase = crate::tasks::active_phase(session_id)?;
    // verifying 允许跑测试(verify 的核心动作),其余写类仍拒绝
    if phase == "verifying" && matches!(tool_name, "test_run" | "shell_exec") {
        return None;
    }
    if phase != "planning" && phase != "verifying" {
        return None;
    }
    Some(format!(
        "{{\"code\":\"phase_denied\",\"message\":\"任务处于 {phase} 阶段,工具 `{tool_name}` 会改动工作区,已拒绝;请在任务总览中切换阶段后重试。\"}}"
    ))
}

/// 写 / 执行类工具:文件写入、命令执行、GUI 与服务操作、子代理。
fn is_write_or_exec(name: &str) -> bool {
    WRITE_TOOL_NAMES.contains(name)
        || name.starts_with("ui_")
        || matches!(name, "delegate" | "spawn_agents" | "design_check")
}
