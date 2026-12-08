//! 工具调度：审批、执行、只读并发与原序消息回填。

use crate::commands::provider::chat::run::RunSink;
use crate::provider::{ChatMessage, StreamChunk, ToolCall};
use serde_json::{Value, json};
use std::path::PathBuf;

use super::approval::ApprovalStore;
use super::dispatch_ctx::DispatchCtx;
pub use super::dispatch_ctx::ToolDispatchOutcome;
pub use super::dispatch_support::ToolExecution;
use super::dispatch_support::{
    ToolCallOutcome, args_summary, ask_approval, block_search, can_parallel_readonly,
    run_readonly_batch,
};
use super::runtime::McpRuntime;
/// 执行一轮 tool_calls:审批 → 反查 server → 调用 → 重组消息。
#[allow(clippy::too_many_arguments)]
pub async fn dispatch_tool_calls(
    app: &tauri::AppHandle,
    tool_calls: Vec<ToolCall>,
    assistant_content: String,
    runtime: &McpRuntime,
    approval: &ApprovalStore,
    decisions: Option<&crate::decision::DecisionStore>,
    data_dir: PathBuf,
    sink: &RunSink,
    cancel: &crate::cancel::CancelFlag,
    deadline: std::time::Instant,
    session_id: Option<&str>,
    sub_llm: Option<&crate::provider::SubLlm>,
) -> ToolDispatchOutcome {
    let assistant_msg = ChatMessage {
        role: "assistant".into(),
        content: assistant_content,
        tool_calls: Some(tool_calls.clone()),
        ..Default::default()
    };
    let ctx = DispatchCtx {
        app,
        runtime,
        approval,
        decisions,
        data_dir: &data_dir,
        sink,
        cancel,
        deadline,
        session_id,
        sub_llm,
    };
    let mut tool_messages = Vec::with_capacity(tool_calls.len());
    let mut executions = Vec::with_capacity(tool_calls.len());
    let mut all_ok = true;
    let mut denied = false;
    let mut write_calls = 0usize;
    let mut cancelled = false;
    let mut index = 0;

    while index < tool_calls.len() {
        // 连续的只读内置工具并发上限为 4；写入/执行工具仍逐个串行。
        // 不跨越写工具分组，避免把读操作提前到写入之前而改变观察结果。
        let parallel = can_parallel_readonly(&tool_calls[index], session_id);
        let mut end = index + 1;
        if parallel {
            while end < tool_calls.len() && can_parallel_readonly(&tool_calls[end], session_id) {
                end += 1;
            }
        }
        let results = if parallel && end - index > 1 {
            let calls = tool_calls[index..end]
                .iter()
                .map(|tc| dispatch_one(&ctx, tc))
                .collect();
            run_readonly_batch(calls).await
        } else {
            vec![dispatch_one(&ctx, &tool_calls[index]).await]
        };

        let mut stop = false;
        for result in results {
            all_ok &= result.ok;
            denied |= result.denied;
            cancelled |= result.cancelled;
            stop |= result.stop;
            if result.write_call {
                write_calls += 1;
            }
            if let Some(execution) = result.execution {
                executions.push(execution);
            }
            tool_messages.push(result.message);
        }
        index = end;
        if stop {
            break;
        }
    }

    if cancelled {
        sink.finish(crate::commands::provider::chat::run::RunStatus::Cancelled);
    }
    let new_messages = super::visual_attach::merge(assistant_msg, tool_messages, session_id);
    ToolDispatchOutcome {
        new_messages,
        all_ok,
        denied,
        write_calls,
        cancelled,
        executions,
    }
}
async fn dispatch_one(ctx: &DispatchCtx<'_>, tc: &ToolCall) -> ToolCallOutcome {
    // 用户已停止生成:剩余工具一律不执行,但必须逐个补回 tool 消息,
    // 否则下一轮请求的 assistant.tool_calls 会缺少对应结果(协议不完整)。
    if ctx.cancel.is_cancelled() {
        return ToolCallOutcome {
            cancelled: true,
            ..ToolCallOutcome::new(&tc.id, "用户已停止生成,该工具未执行。".into())
        };
    }
    let tool_name = tc.function.name.clone();
    // 非空但不是合法 JSON 时通常是输出被截断,绝不能按空参数执行。
    let raw_args = tc.function.arguments.trim();
    let args: Value = match serde_json::from_str::<Value>(raw_args) {
        Ok(v) if v.is_object() => v,
        Ok(_) => json!({}),
        Err(_) if raw_args.is_empty() => json!({}),
        Err(e) => {
            let msg = format!(
                "工具 `{tool_name}` 的参数不是合法 JSON({e});通常是单次输出被截断。\
                 请缩小单次参数,写大文件改用 fs_write_begin → fs_write_chunk(多次)→ fs_write_finish 分批写入后重试。"
            );
            let _ = ctx.sink.send(StreamChunk::ToolCallResult {
                tool_call_id: tc.id.clone(),
                tool_name: tool_name.clone(),
                server_name: "builtin".into(),
                content: msg.clone(),
                ok: false,
                arguments: None,
                elapsed_ms: None,
                log_id: None,
            });
            return ToolCallOutcome::new(&tc.id, msg).record(&tool_name, json!({}), false);
        }
    };
    super::touch::record(ctx.session_id, &tool_name, &args); // N5/N2:最近目录 + 已写文件
    // Chat / Task 模式硬闸门(V50) + N6 写类工具密钥扫描(Task 且 block 时拒绝)
    if let Some(out) = super::mode_gate::gate(ctx.session_id, tc, ctx.sink) {
        return out;
    }
    if let Some(out) = super::secret_gate::gate(ctx.session_id, tc, &args, raw_args, ctx.sink) {
        return out;
    }

    // 内置工具:时间 / 文件 / 白名单 shell 等不走 MCP,但写入与执行仍需审批。
    if is_builtin_tool(&tool_name) {
        // 需求决策:暂停当前工具轮次等待用户提交,结果作为结构化工具结果回填。
        // 它不属于权限审批,也不写文件,故不进入 ask_approval。
        if tool_name == "request_user_decision" {
            return super::decision_tool::execute(
                super::decision_tool::DecisionBranch {
                    app: ctx.app,
                    store: ctx.decisions,
                    session_id: ctx.session_id,
                    sink: ctx.sink,
                    cancel: ctx.cancel,
                    deadline: ctx.deadline,
                },
                tc,
                &tool_name,
                args,
            )
            .await;
        }
        let write_like = builtin_needs_approval(&tool_name);
        let forced = !write_like && reads_outside_workspace(&tool_name, &args, ctx.session_id);
        let exec_args = if write_like || forced {
            match ask_approval(
                ctx.app,
                ctx.approval,
                ctx.data_dir,
                "builtin",
                &tool_name,
                args.clone(),
                forced,
                ctx.session_id,
            )
            .await
            {
                Some(a) => a,
                None => {
                    let msg = format!("用户拒绝执行内置命令 `{tool_name}`。");
                    let mut out = ToolCallOutcome::new(&tc.id, msg);
                    out.denied = true;
                    out.write_call = write_like;
                    return out.record(&tool_name, args, false);
                }
            }
        } else {
            args
        };
        let trust_shell = crate::mcp::approval::effective_mode(
            &crate::mcp::approval::load_policy(ctx.data_dir),
            ctx.data_dir,
            ctx.session_id,
        ) == crate::mcp::ApprovalMode::Full;
        let tool_ctx = crate::mcp::tool_runner::ToolCtx {
            sink: ctx.sink,
            tool_call_id: &tc.id,
            cancel: ctx.cancel,
            deadline: ctx.deadline,
        };
        let started = std::time::Instant::now();
        let (content, ok) = crate::mcp::tool_runner::run_builtin(
            &tool_ctx,
            &tool_name,
            &exec_args,
            trust_shell,
            ctx.session_id,
            ctx.sub_llm
                .map(|llm| {
                    crate::subagent::context(
                        ctx.app,
                        ctx.sink,
                        ctx.runtime,
                        ctx.approval,
                        ctx.data_dir.to_path_buf(),
                        ctx.session_id,
                        llm,
                        ctx.deadline,
                    )
                })
                .as_ref(),
        )
        .await;
        let elapsed_ms = Some(started.elapsed().as_millis() as u64);
        let arguments = args_summary(&exec_args);
        let log_id = super::tool_log_writer::record_tool_log(
            ctx.session_id,
            &tool_name,
            &exec_args,
            &content,
        )
        .await;
        if ok
            && tool_name == "todo_write"
            && let Some(sid) = ctx.session_id
        {
            let snapshot = crate::db::todos::list_async(sid).await.unwrap_or_default();
            crate::diagnostics::safe_emit(ctx.app, &format!("session-todos-{sid}"), snapshot);
        }
        let _ = ctx.sink.send(StreamChunk::ToolCallResult {
            tool_call_id: tc.id.clone(),
            tool_name: tool_name.clone(),
            server_name: "builtin".into(),
            content: content.clone(),
            ok,
            arguments,
            elapsed_ms,
            log_id,
        });
        let mut out = ToolCallOutcome::new(&tc.id, content).record(&tool_name, exec_args, ok);
        out.write_call = write_like;
        if ctx.cancel.is_cancelled() {
            out.cancelled = true;
            out.stop = true;
        }
        return out;
    }

    // 命名空间 `mcp__{server}__{tool}` → (server, 原始工具名),同时兼容旧裸工具名。
    let called_name = tool_name;
    let Some((server, tool_name)) = ctx.runtime.resolve_tool(&called_name).await else {
        let msg = format!(
            "未找到提供工具 `{called_name}` 的已启用 MCP server,调用已跳过。如需使用外部工具,先用 tool_load 加载对应 server 或工具。"
        );
        let _ = ctx.sink.send(StreamChunk::ToolCallResult {
            tool_call_id: tc.id.clone(),
            tool_name: called_name.clone(),
            server_name: "(unknown)".into(),
            content: msg.clone(),
            ok: false,
            arguments: None,
            elapsed_ms: None,
            log_id: None,
        });
        return ToolCallOutcome::new(&tc.id, msg).record(&called_name, args, false);
    };

    if let Some(outcome) = block_search(ctx.session_id, ctx.sink, &server, &tool_name, tc, &args) {
        return outcome;
    }

    // AllowEdited 使用用户改后的参数,executions 同样记录实际执行参数。
    let exec_args = match ask_approval(
        ctx.app,
        ctx.approval,
        ctx.data_dir,
        &server,
        &tool_name,
        args.clone(),
        false,
        ctx.session_id,
    )
    .await
    {
        Some(a) => a,
        None => {
            let msg = format!(
                "用户拒绝执行工具 `{tool_name}`(call_id={})。请改用其他方式回答,不要重复调用。",
                tc.id
            );
            let _ = ctx.sink.send(StreamChunk::ToolCallResult {
                tool_call_id: tc.id.clone(),
                tool_name: called_name.clone(),
                server_name: server.clone(),
                content: msg.clone(),
                ok: false,
                arguments: None,
                elapsed_ms: None,
                log_id: None,
            });
            let mut out = ToolCallOutcome::new(&tc.id, msg);
            out.denied = true;
            return out.record(&called_name, args, false);
        }
    };

    let cfg = crate::mcp::load_or_init(ctx.data_dir);
    if let Some(sc) = cfg.servers.iter().find(|s| s.name == server)
        && let Err(e) = crate::mcp::safety::validate_tool_paths(
            &exec_args,
            &crate::mcp::config::effective_allowed_dirs(sc),
        )
    {
        let msg = format!("工具调用被安全策略拒绝:{e}");
        let _ = ctx.sink.send(StreamChunk::ToolCallResult {
            tool_call_id: tc.id.clone(),
            tool_name: tool_name.clone(),
            server_name: server.clone(),
            content: msg.clone(),
            ok: false,
            arguments: None,
            elapsed_ms: None,
            log_id: None,
        });
        return ToolCallOutcome::new(&tc.id, msg).record(&called_name, exec_args, false);
    }

    let tool_ctx = crate::mcp::tool_runner::ToolCtx {
        sink: ctx.sink,
        tool_call_id: &tc.id,
        cancel: ctx.cancel,
        deadline: ctx.deadline,
    };
    let started = std::time::Instant::now();
    let result = crate::mcp::tool_runner::run_mcp(
        &tool_ctx,
        ctx.runtime,
        &server,
        &tool_name,
        exec_args.clone(),
        ctx.data_dir.to_path_buf(),
    )
    .await;
    let elapsed_ms = Some(started.elapsed().as_millis() as u64);
    let arguments = args_summary(&exec_args);
    let ok = result.ok;
    let content = if ok {
        result.content
    } else {
        format!(
            "工具执行失败:{}",
            result.error.unwrap_or_else(|| "未知错误".into())
        )
    };
    let log_id =
        super::tool_log_writer::record_tool_log(ctx.session_id, &called_name, &exec_args, &content)
            .await;
    let _ = ctx.sink.send(StreamChunk::ToolCallResult {
        tool_call_id: tc.id.clone(),
        tool_name: called_name.clone(),
        server_name: server,
        content: content.clone(),
        ok,
        arguments,
        elapsed_ms,
        log_id,
    });
    let mut out = ToolCallOutcome::new(&tc.id, content).record(&called_name, exec_args, ok);
    if ctx.cancel.is_cancelled() {
        out.cancelled = true;
        out.stop = true;
    }
    out
}

// 内置工具路由(白名单 / 执行)已拆到 builtin.rs,此处仅做转发
#[allow(unused_imports)]
pub(crate) use super::builtin::{builtin_needs_approval, is_builtin_tool, reads_outside_workspace};
