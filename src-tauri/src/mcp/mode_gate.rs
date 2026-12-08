//! Chat / Task 模式硬闸门(V50)。
//!
//! 前端按模式裁剪工具面只是「少给模型看」;真正的边界在这里:
//! 即使模型幻觉调用本机工具,或历史请求重放,chat 模式下也直接拒绝执行。

use crate::mcp::tool_spec::{Capability, capability_of};

/// 构造拒绝结果并推送工具事件;None = 允许执行。
pub(in crate::mcp) fn gate(
    session_id: Option<&str>,
    tc: &crate::provider::ToolCall,
    sink: &crate::commands::provider::chat::run::RunSink,
) -> Option<super::dispatch_support::ToolCallOutcome> {
    let reason = deny_reason(session_id, &tc.function.name).or_else(|| {
        // A1:Task 模式内按阶段收窄(planning 拒写;verifying 仅放行测试)
        super::phase_gate::deny_reason(session_id, &tc.function.name)
    })?;
    let _ = sink.send(crate::provider::StreamChunk::ToolCallResult {
        tool_call_id: tc.id.clone(),
        tool_name: tc.function.name.clone(),
        server_name: "builtin".into(),
        content: reason.clone(),
        ok: false,
        arguments: None,
        elapsed_ms: None,
        log_id: None,
    });
    let mut out = super::dispatch_support::ToolCallOutcome::new(&tc.id, reason).record(
        &tc.function.name,
        serde_json::json!({}),
        false,
    );
    out.denied = true;
    Some(out)
}

/// 返回拒绝原因;None = 允许执行。
///
/// 先判能力面再查库:对话类工具(占 chat 模式绝大多数调用)不产生额外查询。
pub fn deny_reason(session_id: Option<&str>, tool_name: &str) -> Option<String> {
    if capability_of(tool_name) == Capability::Chat {
        return None;
    }
    if crate::db::sessions::resolve_mode(session_id) != "chat" {
        return None;
    }
    Some(format!(
        "{{\"code\":\"mode_denied\",\"message\":\"当前为 Chat 模式,工具 `{tool_name}` 会接触本机,已拒绝执行;需要文件/命令/GUI 能力请切换到 Task 模式。\"}}"
    ))
}

/// chat 模式下过滤 `tool_load` 的加载清单;返回 true = 全部被拒(均为本机工具)。
pub(crate) fn restrict_load(session_id: Option<&str>, names: &mut Vec<String>) -> bool {
    if crate::db::sessions::resolve_mode(session_id) != "chat" {
        return false;
    }
    let before = names.len();
    names.retain(|n| capability_of(n) == Capability::Chat);
    before > 0 && names.is_empty()
}

#[cfg(test)]
mod tests {
    /// 白名单内的对话类工具永远放行(不依赖库状态)。
    #[test]
    fn chat_capable_tools_are_never_denied() {
        assert!(super::deny_reason(None, "web_fetch").is_none());
        assert!(super::deny_reason(Some("missing-session"), "todo_write").is_none());
    }

    /// 无会话上下文时按 task 处理,保持历史行为不被静默收窄。
    #[test]
    fn missing_session_keeps_local_tools_allowed() {
        assert!(super::deny_reason(None, "fs_read").is_none());
        assert!(super::deny_reason(Some("missing-session"), "shell_exec").is_none());
    }
}
