//! 统一「可观测 + 可取消」的工具执行(内置与外部 MCP 共用)。
//!
//! 负责:开始事件、长任务心跳、用户取消与本轮总预算截止。
//! 调度器(dispatcher)只关心审批/日志/消息回填,不再各自拼装这些事件。

use std::time::{Duration, Instant};

use super::dispatch_support::args_summary;
use super::mcp_call::{McpToolCall, McpToolResult};
use super::runtime::McpRuntime;
use crate::commands::provider::chat::run::RunSink;
use crate::provider::StreamChunk;

/// 单次工具执行上下文。
pub(crate) struct ToolCtx<'a> {
    pub sink: &'a RunSink,
    pub tool_call_id: &'a str,
    pub cancel: &'a crate::cancel::CancelFlag,
    /// 本轮对话总时长预算的截止时刻。
    pub deadline: Instant,
}

/// 1s 心跳节拍(跳过堆积的 tick,避免取消/卡顿后连发)。
fn heartbeat_tick() -> tokio::time::Interval {
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    tick
}

/// 执行内置工具:开始事件 + 每秒心跳 + 取消/预算(由 shell 内核消费)。
pub(crate) async fn run_builtin(
    ctx: &ToolCtx<'_>,
    name: &str,
    args: &serde_json::Value,
    trust_shell: bool,
    session_id: Option<&str>,
    orchestration: Option<&crate::subagent::SubagentContext>,
) -> (String, bool) {
    let _ = ctx.sink.send(StreamChunk::ToolCallStarted {
        tool_call_id: ctx.tool_call_id.to_string(),
        tool_name: name.to_string(),
        server_name: "builtin".into(),
        arguments: args_summary(args),
    });
    let progress_sink = ctx.sink.clone();
    let progress_id = ctx.tool_call_id.to_string();
    let progress: crate::mcp::shell::ProgressFn = std::sync::Arc::new(move |s: &str| {
        let text: String = s.chars().take(1000).collect();
        let _ = progress_sink.send(StreamChunk::ToolProgress {
            tool_call_id: progress_id.clone(),
            chunk: text,
        });
    });
    let ctl = crate::mcp::shell::ExecCtl {
        progress: Some(progress),
        cancel: Some(ctx.cancel),
        timeout_secs: None,
        deadline: Some(ctx.deadline),
    };
    let started = Instant::now();
    let sub_llm = orchestration.map(|ctx| ctx.llm.as_ref());
    let fut = crate::mcp::builtin::execute_builtin_with(
        name,
        args,
        trust_shell,
        session_id,
        sub_llm,
        orchestration,
        ctl,
    );
    tokio::pin!(fut);
    let mut tick = heartbeat_tick();
    tick.tick().await; // 跳过立即首 tick,首次心跳在 1s 后
    loop {
        tokio::select! {
            r = &mut fut => return r,
            _ = tick.tick() => {
                let _ = ctx.sink.send(StreamChunk::Heartbeat {
                    phase: "tool".into(),
                    elapsed_ms: started.elapsed().as_millis() as u64,
                });
            }
        }
    }
}

/// 执行外部 MCP 工具:开始事件 + 每秒心跳 + 取消/预算截止。
pub(crate) async fn run_mcp(
    ctx: &ToolCtx<'_>,
    runtime: &McpRuntime,
    server: &str,
    tool: &str,
    args: serde_json::Value,
    data_dir: std::path::PathBuf,
) -> McpToolResult {
    let _ = ctx.sink.send(StreamChunk::ToolCallStarted {
        tool_call_id: ctx.tool_call_id.to_string(),
        tool_name: tool.to_string(),
        server_name: server.to_string(),
        arguments: args_summary(&args),
    });
    let started = Instant::now();
    let fut = runtime.call_tool(
        McpToolCall {
            server_name: server.to_string(),
            tool_name: tool.to_string(),
            arguments: args,
        },
        data_dir,
    );
    tokio::pin!(fut);
    let mut tick = heartbeat_tick();
    tick.tick().await;
    let deadline = tokio::time::Instant::from_std(ctx.deadline);
    loop {
        tokio::select! {
            r = &mut fut => return r,
            _ = tick.tick() => {
                let _ = ctx.sink.send(StreamChunk::Heartbeat {
                    phase: "tool".into(),
                    elapsed_ms: started.elapsed().as_millis() as u64,
                });
            }
            _ = ctx.cancel.cancelled() => {
                return McpToolResult {
                    ok: false,
                    content: String::new(),
                    error: Some("已取消(用户停止生成)".into()),
                };
            }
            _ = tokio::time::sleep_until(deadline) => {
                return McpToolResult {
                    ok: false,
                    content: String::new(),
                    error: Some("工具执行超出本轮总时长预算".into()),
                };
            }
        }
    }
}
