//! dispatcher 的消息/参数辅助(拆出以控制主文件体积)。

use std::future::Future;
use std::time::Duration;

use futures::StreamExt;
use serde_json::{Value, json};
use tauri::Emitter;

use crate::commands::provider::chat::run::RunSink;
use crate::provider::{ChatMessage, StreamChunk, ToolCall};

use super::approval::{APPROVAL_TIMEOUT_SECS, ApprovalResult, ApprovalStore};
use super::builtin::dangerous_shell_pattern;

/// 一次工具调用的内部执行明细，供验证提醒等主循环逻辑消费。
#[derive(Debug, Clone, PartialEq)]
pub struct ToolExecution {
    pub tool_name: String,
    /// 审批后实际交给执行器的参数，而非模型原始参数或 UI 摘要。
    pub arguments: Value,
    pub content: String,
    pub ok: bool,
}

/// 单个 tool_call 的完整产物；并行批处理完成后由 dispatcher 按原序合并。
pub(super) struct ToolCallOutcome {
    pub message: ChatMessage,
    pub execution: Option<ToolExecution>,
    pub ok: bool,
    pub denied: bool,
    pub write_call: bool,
    pub cancelled: bool,
    pub stop: bool,
}

impl ToolCallOutcome {
    pub fn new(tool_call_id: &str, content: String) -> Self {
        Self {
            message: tool_message(tool_call_id, content),
            execution: None,
            ok: true,
            denied: false,
            write_call: false,
            cancelled: false,
            stop: false,
        }
    }

    pub fn record(mut self, tool_name: &str, arguments: Value, ok: bool) -> Self {
        self.ok = ok;
        self.execution = Some(ToolExecution {
            tool_name: tool_name.to_string(),
            arguments,
            content: self.message.content.clone(),
            ok,
        });
        self
    }
}

/// 搜索通道的运行时硬门槛(P1-1 改为「有限补检」):
/// 联网开启时每轮最多放行 2 次补充检索(预算由 `mcp_collect_tools` 按轮重置),
/// 用尽后与联网关闭时一样硬拒绝,避免绕过工具下发或动态加载反复搜答案。
pub(super) fn block_search(
    session_id: Option<&str>,
    sink: &RunSink,
    server: &str,
    tool: &str,
    call: &ToolCall,
    args: &Value,
) -> Option<ToolCallOutcome> {
    let policy = crate::websearch::SearchPolicy::for_session(session_id)?;
    if !policy.manages(server, tool) {
        return None;
    }
    if policy.is_enabled() && crate::websearch::try_consume_search(session_id).is_some() {
        return None;
    }
    let called = call.function.name.clone();
    let msg = if policy.is_enabled() {
        policy.supplement_exhausted().to_string()
    } else {
        policy.guidance().to_string()
    };
    let _ = sink.send(StreamChunk::ToolCallResult {
        tool_call_id: call.id.clone(),
        tool_name: called.clone(),
        server_name: server.into(),
        content: msg.clone(),
        ok: false,
        arguments: args_summary(args),
        elapsed_ms: Some(0),
        log_id: None,
    });
    Some(ToolCallOutcome::new(&call.id, msg).record(&called, args.clone(), false))
}

/// 只有明确无副作用的内置只读工具参与并发；MCP 名称不可作为只读依据。
pub(super) fn can_parallel_readonly(tc: &ToolCall, session_id: Option<&str>) -> bool {
    const NAMES: &[&str] = &[
        "fs_read",
        "fs_list",
        "fs_grep",
        "code_map",
        "code_search",
        "file_extract",
        "zip_list",
        "doc_search",
        "doc_read",
        "doc_list",
        "sys_overview",
        "sys_processes",
        "sys_disks",
        "sys_networks",
        "get_now",
        "task_output",
    ];
    let name = tc.function.name.as_str();
    if !NAMES.contains(&name) {
        return false;
    }
    let raw = tc.function.arguments.trim();
    let args: Value = if raw.is_empty() {
        json!({})
    } else {
        match serde_json::from_str::<Value>(raw) {
            Ok(value) if value.is_object() => value,
            _ => return false,
        }
    };
    !super::builtin::reads_outside_workspace(name, &args, session_id)
}

/// 只读调用最多同时推进 4 个；`buffered` 保证输出仍与输入顺序一致。
pub(super) async fn run_readonly_batch<F>(calls: Vec<F>) -> Vec<F::Output>
where
    F: Future,
{
    futures::stream::iter(calls).buffered(4).collect().await
}

/// 工具流水(P6):实际执行参数的紧凑摘要,截断到 500 字符,避免撑爆 maf-tool 块。
pub(crate) fn args_summary(args: &Value) -> Option<String> {
    let s = serde_json::to_string(args).unwrap_or_default();
    if s.is_empty() || s == "{}" || s == "null" {
        return None;
    }
    Some(s.chars().take(500).collect())
}

/// 构造一条带 tool_call_id 的 tool 消息,回填给模型。
pub(super) fn tool_message(tool_call_id: &str, content: String) -> ChatMessage {
    ChatMessage {
        role: "tool".into(),
        content,
        tool_call_id: Some(tool_call_id.to_string()),
        ..Default::default()
    }
}

/// 走一次 HITL 审批。返回 Some(实际执行参数) 表示放行,None 表示拒绝/超时/通道不可用。
/// 以下情况直接放行(「解放双手」):
///   1. 会话内已点过「始终允许」
///   2. 审批档为「完全信任」—— 绝不弹窗(含高危 shell / 工作区外读取),仅写审计日志
///   3. 「工作区」档下判定为只读 / 工作区内写,或命中附加白名单
///
/// `forced=true` 仅在非「完全信任」档下强制人工确认(跳过白名单/会话常允许):
///   - D3 工作区外读取(低风险但需确认)
///   - P1 高危 shell 命令
#[allow(clippy::too_many_arguments)]
pub(super) async fn ask_approval(
    app: &tauri::AppHandle,
    approval: &ApprovalStore,
    data_dir: &std::path::Path,
    server: &str,
    tool: &str,
    args: Value,
    forced: bool,
    session_id: Option<&str>,
) -> Option<Value> {
    // P1:高危 shell 命令(格式化/删根/改注册表等)强制人工确认。
    // `confirm` 是模型可写的工具参数,不作为人类确认依据,在此统一忽略。
    let danger = dangerous_shell_pattern(server, tool, &args);
    let forced = forced || danger.is_some();
    if !forced && approval.is_session_allowed(server, tool).await {
        return Some(args);
    }
    // 审批档是全局永久设置(设置页统一授权,持久化在 mcp-approval.json):
    // 所有会话、所有环境共用一个档位,不存在会话级覆盖。
    let policy = super::approval::load_policy(data_dir);
    // 完全信任:绝不弹窗 —— forced(工作区外读取 / 高危 shell)同样直接放行,仅留审计记录。
    // 能力令牌已移除:full 档直接放行、无需令牌出口;其余档按白名单/工作区规则判定。
    if policy.mode == super::approval::ApprovalMode::Full {
        crate::mcp::audit(
            data_dir,
            "full_trust_call",
            server,
            tool,
            &format!(
                "mode=full;forced={forced};danger={};跳过审批直接执行",
                danger.as_deref().unwrap_or("-"),
            ),
        );
        return Some(args);
    }
    let risk = super::approval::assess_risk(server, tool, &args);
    if !forced && !policy.requires_approval_in(session_id, server, tool, risk, &args) {
        crate::mcp::audit(
            data_dir,
            "approval_skip",
            server,
            tool,
            &format!("mode={:?} risk={:?}", policy.mode, risk),
        );
        return Some(args);
    }
    let (_id, mut req, rx) = approval.register(server, tool, args.clone()).await;
    if let Some(pattern) = &danger {
        // P1:高危 shell 必须醒目提示命中的危险片段,由用户决定是否执行
        req.risk = super::approval::ApprovalRisk::High;
        req.reason = format!(
            "检测到高风险命令片段 `{pattern}`(可能导致数据丢失或系统损坏),请确认无误后再放行"
        );
    } else if forced {
        // 工作区外读取:低风险工具也要把风险标成 High 并说明原因,前端弹窗才会醒目
        req.risk = super::approval::ApprovalRisk::High;
        req.reason = format!("工具 `{tool}` 要读取工作区外的本机文件,请确认路径无误后再放行");
    }
    // 通知前端弹审批框;emit 失败(窗口已关)按拒绝处理,避免无审批执行
    if app.emit("mcp-approval-request", &req).is_err() {
        return None;
    }
    match tokio::time::timeout(Duration::from_secs(APPROVAL_TIMEOUT_SECS), rx).await {
        Ok(Ok(ApprovalResult::Allow)) => Some(args),
        // 用户改过参数 → 必须用改后的参数执行,否则改参数毫无意义
        Ok(Ok(ApprovalResult::AllowEdited { arguments })) => Some(arguments),
        Ok(Ok(ApprovalResult::AllowAlways)) => {
            approval.mark_session_allowed(server, tool).await;
            Some(args)
        }
        Ok(Ok(ApprovalResult::Deny)) | Ok(Err(_)) | Err(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use serde_json::json;

    use super::*;

    fn call(name: &str) -> ToolCall {
        ToolCall {
            id: "call-1".into(),
            r#type: "function".into(),
            function: crate::provider::ToolCallFunction {
                name: name.into(),
                arguments: "{}".into(),
            },
        }
    }

    #[test]
    fn only_safe_builtin_reads_join_parallel_batches() {
        assert!(can_parallel_readonly(&call("fs_read"), None));
        assert!(can_parallel_readonly(&call("fs_grep"), None));
        assert!(!can_parallel_readonly(&call("fs_write"), None));
        assert!(!can_parallel_readonly(&call("shell_exec"), None));
        assert!(!can_parallel_readonly(&call("todo_write"), None));
        assert!(!can_parallel_readonly(&call("delegate"), None));
        assert!(!can_parallel_readonly(&call("web_fetch"), None));
        assert!(!can_parallel_readonly(
            &call("mcp__server__read_file"),
            None
        ));

        let mut invalid = call("fs_read");
        invalid.function.arguments = "{".into();
        assert!(!can_parallel_readonly(&invalid, None));
    }

    #[test]
    fn outside_workspace_reads_stay_on_serial_approval_path() {
        let outside = std::env::temp_dir().join(format!("maf-read-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&outside).unwrap();
        let mut read = call("fs_read");
        read.function.arguments = json!({"path": outside.to_string_lossy()}).to_string();
        assert!(!can_parallel_readonly(&read, None));
        std::fs::remove_dir_all(outside).ok();
    }

    #[tokio::test]
    async fn readonly_batch_limits_concurrency_and_preserves_execution_order() {
        let active = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let calls = (0..5)
            .map(|index| {
                let active = active.clone();
                let peak = peak.clone();
                async move {
                    let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                    peak.fetch_max(now, Ordering::SeqCst);
                    // 较早的调用更晚完成，以验证结果不是按完成先后合并。
                    tokio::time::sleep(Duration::from_millis((5 - index) * 5)).await;
                    active.fetch_sub(1, Ordering::SeqCst);
                    ToolCallOutcome::new(&format!("call-{index}"), format!("result-{index}"))
                        .record(
                            "fs_read",
                            json!({ "path": format!("file-{index}.rs"), "actual": true }),
                            index != 4,
                        )
                }
            })
            .collect();
        let results = run_readonly_batch(calls).await;

        assert_eq!(peak.load(Ordering::SeqCst), 4);
        let ids: Vec<_> = results
            .iter()
            .map(|r| r.message.tool_call_id.as_deref().unwrap())
            .collect();
        assert_eq!(ids, ["call-0", "call-1", "call-2", "call-3", "call-4"]);
        for (index, result) in results.iter().enumerate() {
            let execution = result.execution.as_ref().unwrap();
            assert_eq!(execution.tool_name, "fs_read");
            assert_eq!(execution.arguments["path"], format!("file-{index}.rs"));
            assert_eq!(execution.arguments["actual"], true);
            assert_eq!(execution.content, format!("result-{index}"));
            assert_eq!(execution.ok, index != 4);
        }
    }
}
