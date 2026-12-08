//! `request_user_decision` 在 dispatcher 中的接线:事件、耗时与结果回填。
//!
//! 具体等待/自动决策逻辑在 `crate::decision::handle_tool_call`;这里只负责
//! 与普通内置工具一致的 ToolCallStarted / ToolCallResult 事件和人工等待剔除。

use serde_json::Value;

use crate::commands::provider::chat::run::RunSink;
use crate::decision::DecisionStore;
use crate::provider::{StreamChunk, ToolCall};

use super::dispatch_support::{ToolCallOutcome, args_summary};

pub(crate) struct DecisionBranch<'a> {
    pub app: &'a tauri::AppHandle,
    pub store: Option<&'a DecisionStore>,
    pub session_id: Option<&'a str>,
    pub sink: &'a RunSink,
    pub cancel: &'a crate::cancel::CancelFlag,
    pub deadline: std::time::Instant,
}

pub(crate) async fn execute(
    branch: DecisionBranch<'_>,
    tc: &ToolCall,
    tool_name: &str,
    args: Value,
) -> ToolCallOutcome {
    let started = std::time::Instant::now();
    let _ = branch.sink.send(StreamChunk::ToolCallStarted {
        tool_call_id: tc.id.clone(),
        tool_name: tool_name.to_string(),
        server_name: "builtin".into(),
        arguments: args_summary(&args),
    });
    let outcome = crate::decision::handle_tool_call(
        branch.app,
        branch.store,
        branch.session_id,
        branch.sink.run_id(),
        &tc.id,
        &args,
        branch.sink,
        branch.cancel,
        branch.deadline,
    )
    .await;
    // 人工等待时长不计入工具耗时统计。
    let elapsed = started.elapsed().saturating_sub(outcome.waited);
    let log_id = super::tool_log_writer::record_tool_log(
        branch.session_id,
        tool_name,
        &args,
        &outcome.content,
    )
    .await;
    let _ = branch.sink.send(StreamChunk::ToolCallResult {
        tool_call_id: tc.id.clone(),
        tool_name: tool_name.to_string(),
        server_name: "builtin".into(),
        content: outcome.content.clone(),
        ok: outcome.ok,
        arguments: args_summary(&args),
        elapsed_ms: Some(elapsed.as_millis() as u64),
        log_id,
    });
    let mut out = ToolCallOutcome::new(&tc.id, outcome.content).record(tool_name, args, outcome.ok);
    if outcome.cancelled {
        out.cancelled = true;
        out.stop = true;
    }
    out
}
