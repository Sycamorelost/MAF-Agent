//! 单个子代理的独立消息循环、角色工具白名单与取消处理。

use std::time::Instant;

use futures::StreamExt;
use serde_json::json;

use crate::mcp::dispatcher::dispatch_tool_calls;
use crate::provider::{ChatMessage, ChatRequest, StreamChunk};

use super::journal::WriteJournal;
use super::manager;
use super::receipt::{self, Receipt, ReceiptStatus};
use super::worktree::Worktree;
use super::{AgentSpawn, AgentStatus, AgentTask, Role, SubagentContext};

#[cfg(test)]
pub(crate) use super::policy::{tool_allowed, tools_for};

const MAX_TOOL_ROUNDS: usize = 200;

pub(crate) struct RunOutcome {
    pub status: AgentStatus,
    pub receipt: Receipt,
    pub action: Option<String>,
    pub retryable: bool,
}

impl RunOutcome {
    fn failed(reason: String, files: Vec<String>, retryable: bool) -> Self {
        Self {
            status: AgentStatus::Failed,
            receipt: Receipt::failure(&reason, files),
            action: Some("执行失败".into()),
            retryable,
        }
    }

    fn cancelled(reason: &str, files: Vec<String>) -> Self {
        Self {
            status: AgentStatus::Cancelled,
            receipt: Receipt::failure(reason, files),
            action: Some("已取消".into()),
            retryable: false,
        }
    }

    fn partial(reason: &str, files: Vec<String>) -> Self {
        Self {
            status: AgentStatus::Partial,
            receipt: Receipt::partial(reason, files),
            action: Some("已超时，上交部分结果".into()),
            retryable: false,
        }
    }
}

pub(crate) async fn run(
    ctx: &SubagentContext,
    task: &AgentTask,
    spec: &AgentSpawn,
    worktree: Option<&Worktree>,
) -> RunOutcome {
    let mut journal = match worktree {
        Some(tree) => WriteJournal::isolated(tree.path.clone()),
        None => WriteJournal::default(),
    };
    let mut outcome = run_inner(ctx, task, spec, &mut journal, worktree).await;
    for file in journal.files() {
        if !outcome.receipt.files.contains(&file) {
            outcome.receipt.files.push(file);
        }
    }
    if worktree.is_none()
        && task.role == Role::Worker
        && outcome.status == AgentStatus::Failed
        && !outcome.receipt.files.is_empty()
    {
        outcome.receipt.issues.extend(journal.rollback());
        outcome.receipt.issues.truncate(30);
    }
    outcome
}

async fn run_inner(
    ctx: &SubagentContext,
    task: &AgentTask,
    spec: &AgentSpawn,
    journal: &mut WriteJournal,
    worktree: Option<&Worktree>,
) -> RunOutcome {
    let tools = super::policy::tools_for_spawn(spec);
    let system = super::policy::system_prompt(
        spec,
        worktree.map(|tree| tree.path.to_string_lossy()).as_deref(),
    );
    let model = spec
        .definition
        .as_ref()
        .and_then(|definition| definition.model.clone())
        .unwrap_or_else(|| ctx.llm.model.clone());
    let mut messages = vec![
        ChatMessage {
            role: "system".into(),
            content: system,
            ..Default::default()
        },
        ChatMessage {
            role: "user".into(),
            content: spec.task.clone(),
            ..Default::default()
        },
    ];
    let root_cancel = manager::root_cancel(&ctx.root_id);
    let parent_cancel = ctx.sink.cancel_flag();
    let mut files = Vec::new();
    let mut tool_errors = Vec::new();
    let mut had_tool_failure = false;
    let mut tool_rounds = 0usize;

    loop {
        manager::action(
            ctx,
            &task.id,
            format!("模型推理（工具轮次 {tool_rounds}/{MAX_TOOL_ROUNDS}）"),
        );
        let request = ChatRequest {
            model: model.clone(),
            messages: messages.clone(),
            tools: (!tools.is_empty()).then(|| tools.clone()),
            tool_choice: (!tools.is_empty()).then(|| json!("auto")),
            stream: true,
            ..Default::default()
        };
        let estimated = estimate_request(&request, &model) as u64;
        let delay = ctx.deadline.saturating_duration_since(Instant::now());
        let response = tokio::select! {
            response = ctx.llm.provider.chat_stream(request) => response,
            _ = root_cancel.cancelled() => return RunOutcome::cancelled("任务树已取消。", files),
            _ = parent_cancel.cancelled() => return RunOutcome::cancelled("父任务已取消。", files),
            _ = tokio::time::sleep(delay) => return RunOutcome::partial("任务树已超过整树 deadline。", files),
        };
        let mut stream = match response {
            Ok(stream) => stream,
            Err(error) => return RunOutcome::failed(format!("模型请求失败：{error}"), files, true),
        };
        let mut text = String::new();
        let mut calls = None;
        let mut stream_error = None;
        let mut used_tokens = 0u64;

        loop {
            let delay = ctx.deadline.saturating_duration_since(Instant::now());
            let next = tokio::select! {
                next = stream.next() => next,
                _ = root_cancel.cancelled() => return RunOutcome::cancelled("任务树已取消。", files),
                _ = parent_cancel.cancelled() => return RunOutcome::cancelled("父任务已取消。", files),
                _ = tokio::time::sleep(delay) => return RunOutcome::partial("任务树已超过整树 deadline。", files),
            };
            let Some(chunk) = next else { break };
            match chunk {
                StreamChunk::Delta { content } => text.push_str(&content),
                StreamChunk::ToolCalls { calls: next_calls } => calls = Some(next_calls),
                StreamChunk::Usage {
                    input_tokens,
                    output_tokens,
                    total_tokens,
                    ..
                } => {
                    used_tokens = token_total(input_tokens, output_tokens, total_tokens);
                }
                StreamChunk::Done {
                    prompt_tokens,
                    completion_tokens,
                    ..
                } => {
                    let done_tokens = token_total(prompt_tokens, completion_tokens, None);
                    if done_tokens > 0 {
                        used_tokens = done_tokens;
                    }
                    break;
                }
                StreamChunk::Error { message } => {
                    stream_error = Some(message);
                    break;
                }
                _ => {}
            }
        }
        if used_tokens == 0 {
            used_tokens = estimated.saturating_add((text.chars().count() / 4) as u64);
        }
        if let Err(error) = manager::charge_tokens(&ctx.root_id, used_tokens) {
            return RunOutcome::failed(error, files, false);
        }
        if let Some(error) = stream_error {
            return RunOutcome::failed(error, files, true);
        }

        let Some(tool_calls) = calls.filter(|calls| !calls.is_empty()) else {
            if text.trim().is_empty() {
                return RunOutcome::failed("模型未返回最终回执。".into(), files, true);
            }
            let fallback = if had_tool_failure {
                ReceiptStatus::Partial
            } else {
                ReceiptStatus::Completed
            };
            let execution_error = (!tool_errors.is_empty()).then(|| tool_errors.join("；"));
            let mut parsed = receipt::parse(&text, fallback, files, execution_error.as_deref());
            if had_tool_failure && parsed.status == ReceiptStatus::Completed {
                parsed.status = ReceiptStatus::Partial;
            }
            let status = AgentStatus::from(parsed.status);
            let retryable = status == AgentStatus::Failed;
            return RunOutcome {
                status,
                receipt: parsed,
                action: Some("回执已生成".into()),
                retryable,
            };
        };

        if tool_rounds >= MAX_TOOL_ROUNDS {
            return RunOutcome::failed(
                format!("工具调用超过 {MAX_TOOL_ROUNDS} 轮上限。"),
                files,
                false,
            );
        }
        if let Some(name) = tool_calls
            .iter()
            .map(|c| c.function.name.as_str())
            .find(|name| !super::policy::spawn_tool_allowed(spec, name))
        {
            return RunOutcome::failed(
                format!("角色 {:?} 无权调用工具 `{name}`，已阻止执行。", task.role),
                files,
                false,
            );
        }
        let (tool_calls, scopes) = match worktree {
            Some(tree) => match tree.prepare_calls(tool_calls, &spec.scope) {
                Ok(prepared) => prepared,
                Err(error) => return RunOutcome::failed(error, files, false),
            },
            None => (tool_calls, spec.scope.clone()),
        };
        if let Err(error) =
            journal.validate(task.role, &scopes, ctx.session_id.as_deref(), &tool_calls)
        {
            return RunOutcome::failed(error, files, false);
        }
        tool_rounds += 1;
        manager::action(ctx, &task.id, format!("执行第 {tool_rounds} 轮工具调用"));
        let delay = ctx.deadline.saturating_duration_since(Instant::now());
        let outcome = tokio::select! {
            outcome = dispatch_tool_calls(
                &ctx.app,
                tool_calls,
                text,
                &ctx.runtime,
                &ctx.approval,
                None,
                ctx.data_dir.clone(),
                &ctx.sink,
                &parent_cancel,
                ctx.deadline,
                ctx.session_id.as_deref(),
                Some(ctx.llm.as_ref()),
            ) => outcome,
            _ = root_cancel.cancelled() => return RunOutcome::cancelled("任务树已取消。", files),
            _ = parent_cancel.cancelled() => return RunOutcome::cancelled("父任务已取消。", files),
            _ = tokio::time::sleep(delay) => return RunOutcome::partial("任务树已超过整树 deadline。", files),
        };
        if outcome.cancelled {
            return RunOutcome::cancelled("父任务已取消。", files);
        }
        messages.extend(outcome.new_messages);
        had_tool_failure |= !outcome.all_ok;
        for execution in outcome.executions {
            if execution.ok
                && let Some(path) = journal.record(
                    &execution.tool_name,
                    &execution.arguments,
                    &execution.content,
                    ctx.session_id.as_deref(),
                )
                && !files.contains(&path)
            {
                files.push(path);
            }
            if !execution.ok {
                tool_errors.push(format!("{}：{}", execution.tool_name, execution.content));
            }
        }
    }
}

fn token_total(input: Option<u32>, output: Option<u32>, total: Option<u32>) -> u64 {
    total.map(u64::from).unwrap_or_else(|| {
        u64::from(input.unwrap_or(0)).saturating_add(u64::from(output.unwrap_or(0)))
    })
}

fn estimate_request(request: &ChatRequest, model: &str) -> usize {
    let messages = serde_json::to_string(&request.messages).unwrap_or_default();
    let tools = serde_json::to_string(&request.tools).unwrap_or_default();
    crate::commands::provider::context_budget::estimate_tokens(&messages, Some(model))
        + crate::commands::provider::context_budget::estimate_tokens(&tools, Some(model))
}
