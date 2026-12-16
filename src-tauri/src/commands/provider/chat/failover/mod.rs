//! 带多 Key 轮换与故障转移的流式对话主循环。

mod budget;
mod decisions;
mod failure;
mod followup;
mod guards;
mod heartbeat;
mod hints;
mod prepare;
mod runner;
mod stream;
mod types;
mod usage;
mod verification;

use std::time::{Duration, Instant};

use crate::db::usage as db_usage;
use crate::mcp::on_demand;
use crate::provider::{
    ChatMessage, ChatRequest, StreamChunk, ToolCall, keychain,
    rotation::{self, KeyCandidate, RotationConfig, RotationState},
    templates,
};

use super::super::context_budget::ContextBudget;
use super::super::failover::next_request_id;
use super::super::keys::{ChatSpec, build_openai, rotation_group, slot_label};
use super::super::stream::StreamCancelState;
use super::run::RunSink;
use decisions::{RunModeGuard, apply_explicit_hint};
use guards::{remaining_budget, timeout_message};
use stream::{StreamOutcome, consume_stream};
pub(crate) use types::Attribution;
use usage::record_success;

/// 按候选 Key 逐个尝试；全部耗尽时只推一次 Error。
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_chat_with_failover(
    spec: ChatSpec,
    mut req: ChatRequest,
    sink: RunSink,
    state: RotationState,
    cfg: RotationConfig,
    attr: Attribution,
    cancel_state: StreamCancelState,
    cancel_id: String,
    cancel_rx: futures::channel::oneshot::Receiver<()>,
    app: tauri::AppHandle,
    mcp_runtime: crate::mcp::McpRuntime,
    approval_store: crate::mcp::ApprovalStore,
    decision_store: crate::decision::DecisionStore,
) {
    // panic 兜底用的 sink 副本(必须在使用 work 之前克隆)
    let panic_sink = sink.clone();
    let work = async move {
        let _run_mode_guard = RunModeGuard::new(decision_store.clone(), sink.run_id().to_string());
        apply_explicit_hint(&decision_store, sink.run_id(), &req.messages);
        let group = rotation_group(&spec.provider_id, &spec.base_url);
        let request_id = next_request_id();
        let started = Instant::now();
        // 每次请求开始时读一次设置(默认 10 分钟,已夹到 1..=1440):改完设置对下一次请求生效
        let total_minutes = crate::settings::chat_timeout_minutes();
        let total_timeout = Duration::from_secs(u64::from(total_minutes) * 60);
        let run_budget = budget::RunBudget::load();
        let defer_done = run_budget.is_enabled();
        let mut run_usage = budget::RunUsage::default();
        // D5:按模型上下文窗口算预算(未知窗口回落 48k 字符),整轮对话只算一次
        let budget = ContextBudget::for_model(&spec.provider_id, &spec.model);
        let mut stream_options = cfg.supports_stream_options;
        let mut last_error: Option<String> = None;
        // 工具调用轮次(模型每次要求调工具算一轮;上限 200 轮,支持长任务连续执行)
        const MAX_TOOL_ROUNDS: usize = 200;
        let mut round: usize = 0;
        // M1:首 chunk 前瞬时错误的退避重试计数(最多 2 次;已有正文后失效)
        let mut transient_retries: u32 = 0;
        // 任务清单同步:模型连续未回写 todo 的轮数(达阈值随下一轮顺带提醒,不额外耗轮)
        let mut todo_idle_rounds: u32 = 0;
        // 收尾同步:nudged=已补过一轮(至多一轮,防死循环);
        // pending=最终 Done 已就绪、待注入提醒(注入后立即复位,绝不二次触发)
        let mut todo_nudged = false;
        let mut todo_hint_sent = false; // 复杂度兜底:多步但无清单时只提醒一次
        let mut verification = verification::VerificationState::default();
        let data_dir = crate::paths::data_dir();
        // harness 子调用通道(上下文压缩 / delegate 委派):取最小槽位 Key 构造一次,全程复用;
        // 无 Key 时为 None,子功能自动降级,主对话不受影响
        let sub_llm = super::super::keys::build_sub_llm(&spec);
        // P0-B:工具执行共用同一个取消令牌与本轮总预算截止
        let cancel = sink.cancel_flag();
        let deadline = started + total_timeout;
        'rounds: loop {
            let mut cands = match prepare::round(
                &app,
                &sink,
                &mut req,
                sub_llm.as_ref(),
                attr.session_id.as_deref(),
                &budget,
                &spec,
                &cfg,
                &started,
                total_timeout,
                total_minutes,
            )
            .await
            {
                Ok(cands) => cands,
                Err(message) => {
                    let _ = sink.send(StreamChunk::Error { message });
                    return;
                }
            };
            // 每候选至多一次 + 1 次 stream_options 回退 + 1 次 reasoning 回退;
            // fallback_cand 记录 stream_options 被拒后要重试的候选。
            let max_attempts = cands.len() + 2;
            let mut fallback_cand: Option<KeyCandidate> = None;
            for _ in 0..max_attempts {
                if cands.is_empty() {
                    break;
                }
                let cand = match fallback_cand.take() {
                    Some(c) => c,
                    None => match state.pick(&group, &cands) {
                        Some(i) => cands[i].clone(),
                        None => break,
                    },
                };
                let own = cand.provider_id == spec.provider_id;
                let cand_cfg = if own {
                    cfg.clone()
                } else {
                    rotation::config_for(&cand.provider_id)
                };
                let label = slot_label(&cand_cfg, cand.slot);
                let provider_name = if own {
                    Some(spec.display_name.clone())
                } else {
                    templates::find_template(&cand.provider_id).map(|t| t.display_name)
                };
                let key = match keychain::load_slot(&cand.provider_id, cand.slot) {
                    Ok(Some(k)) => k,
                    Ok(None) => {
                        // 密钥文件缺失:剔除该候选继续
                        cands.retain(|c| c.cooldown_key() != cand.cooldown_key());
                        continue;
                    }
                    Err(e) => {
                        last_error = Some(e);
                        break;
                    }
                };
                let masked = db_usage::mask_key(&key);
                let provider = build_openai(&spec, &key, stream_options);
                // P1-4/P2:建立连接前知会前端,连接与等 2xx 共用本轮剩余总预算。
                let _ = sink.send(StreamChunk::Phase {
                    phase: "connecting".into(),
                });

                let connect = tokio::time::timeout(
                    remaining_budget(&started, total_timeout),
                    provider.chat_stream(req.clone()),
                )
                .await;
                match connect {
                    Ok(Ok(mut stream)) => {
                        // 首次 2xx 后即锁定该 Key:stream 期间绝不换 Key
                        let StreamOutcome {
                            mut assistant_text,
                            mut reasoning_text,
                            mut pending_calls,
                            toks,
                            reasoning_toks,
                            cache,
                            stream_err,
                            saw_done,
                            timed_out,
                            first_token_ms,
                            todo_sync_pending,
                            verification_sync_pending,
                            transient_preamble_err,
                        } = consume_stream(
                            &mut stream,
                            &sink,
                            &started,
                            total_timeout,
                            &attr,
                            todo_nudged,
                            verification.needs_nudge(),
                            defer_done,
                        )
                        .await;
                        // M1:首 chunk 前的瞬时错误(429/5xx/网络)——尚未向用户渲染任何正文,
                        // 可以在不重复内容的前提下退避重试同一轮,最多 2 次(1s, 3s)。
                        // 已有任何正文/工具调用时该标记为 false,绝不会走这里。
                        if transient_preamble_err && transient_retries < 2 && !sink.is_cancelled() {
                            transient_retries += 1;
                            let backoff = [Duration::from_secs(1), Duration::from_secs(3)]
                                [transient_retries as usize - 1];
                            log::warn!(
                                "[chat-run] 首 chunk 前瞬时错误({:?});{backoff:?} 后第 {transient_retries} 次重试",
                                stream_err
                            );
                            // 退避期间监听取消,避免用户点「停止」后还干等。
                            tokio::select! {
                                _ = tokio::time::sleep(backoff) => {}
                                _ = cancel.cancelled() => {
                                    return;
                                }
                            }
                            if sink.is_cancelled() {
                                return;
                            }
                            continue 'rounds;
                        }
                        let timeout_error = timed_out.then(|| timeout_message(total_minutes));
                        let actual_cost = record_success(
                            &request_id,
                            &started,
                            &spec,
                            &cand,
                            provider_name.clone(),
                            label.clone(),
                            masked.clone(),
                            &attr,
                            toks,
                            reasoning_toks,
                            cache,
                            first_token_ms,
                            stream_err.as_ref().or(timeout_error.as_ref()),
                        )
                        .await;
                        let delta = budget::usage_delta(
                            &req,
                            &assistant_text,
                            &reasoning_text,
                            pending_calls.as_deref(),
                            toks,
                            cache.cached_tokens,
                            actual_cost,
                            attr.pricing.as_ref(),
                        );
                        let budget_error =
                            budget::account(&sink, &mut run_usage, run_budget, delta);
                        if stream_err.is_none()
                            && let Some(message) = budget_error
                        {
                            let _ = sink.send(StreamChunk::Error { message });
                            return;
                        }
                        if let Some(message) = timeout_error {
                            let _ = sink.send(StreamChunk::Error { message });
                            return;
                        }

                        // 收尾补轮:先同步 todo / 验证代码,再真正结束;两者每轮至多各触发一次。
                        if (todo_sync_pending || verification_sync_pending)
                            && pending_calls.is_none()
                        {
                            if stream_err.is_none() && round < MAX_TOOL_ROUNDS {
                                let instruction = if todo_sync_pending {
                                    todo_nudged = true;
                                    "结束前必须先用 todo_write 同步任务清单:完成项置为 completed,未完成项如实保留 pending/in_progress;若全部完成则全部置为 completed。只调用工具同步,不要重复正文。".into()
                                } else {
                                    verification.mark_nudged();
                                    verification::VerificationState::nudge_message()
                                };
                                round += 1;
                                followup::inject(
                                    &mut req,
                                    &mut assistant_text,
                                    &mut reasoning_text,
                                    instruction,
                                );
                                continue 'rounds;
                            }
                            // 已达轮次上限:补发被吞掉的 Done,保证前端正常收流。
                            let _ = sink.send(StreamChunk::Done {
                                finish_reason: Some("stop".into()),
                                prompt_tokens: toks.0,
                                completion_tokens: toks.1,
                                total_tokens: toks.2,
                                reasoning_tokens: reasoning_toks,
                                cached_tokens: cache.cached_tokens,
                                cache_write_tokens: cache.cache_write_tokens,
                                uncached_input_tokens: cache.uncached_input_tokens,
                                cache_mode: cache.cache_mode,
                            });
                            return;
                        }
                        // Phase 5e:模型请求调用工具 → 审批 + 执行 + 回填消息,再发起下一轮
                        if let Some(calls) = pending_calls.take() {
                            if round >= MAX_TOOL_ROUNDS {
                                let _ = sink.send(StreamChunk::Delta {
                                    content: format!(
                                        "\n\n> 已达到 {MAX_TOOL_ROUNDS} 轮工具调用上限,后续工具调用已停止,请基于已有信息作答。\n"
                                    ),
                                });
                                // 收流必须由这里补一个 done,否则前端一轮都等不到结束信号
                                let _ = sink.send(StreamChunk::Done {
                                    finish_reason: Some("tool_round_limit".into()),
                                    prompt_tokens: toks.0,
                                    completion_tokens: toks.1,
                                    total_tokens: toks.2,
                                    reasoning_tokens: reasoning_toks,
                                    cached_tokens: cache.cached_tokens,
                                    cache_write_tokens: cache.cache_write_tokens,
                                    uncached_input_tokens: cache.uncached_input_tokens,
                                    cache_mode: cache.cache_mode,
                                });
                                return;
                            }
                            round += 1;
                            sink.note_tool_round();
                            // 任务清单多轮未同步检测:本轮是否回写了 todo(用于下方顺带提醒)
                            let wrote_todos = calls.iter().any(|c| c.function.name == "todo_write");
                            let outcome = crate::mcp::dispatcher::dispatch_tool_calls(
                                &app,
                                calls,
                                std::mem::take(&mut assistant_text),
                                &mcp_runtime,
                                &approval_store,
                                Some(&decision_store),
                                data_dir.clone(),
                                &sink,
                                &cancel,
                                deadline,
                                attr.session_id.as_deref(),
                                sub_llm.as_ref(),
                            )
                            .await;
                            let observations = verification::observations(&outcome.executions);
                            verification.observe(&observations);
                            let verification_stop = verification.take_stop_notice();
                            req.messages.extend(outcome.new_messages);
                            // 用户已停止生成:调度层已把 run 标记为 Cancelled,不再发起下一轮
                            if outcome.cancelled {
                                return;
                            }
                            // tool_load 新加载的工具本轮立即补充进请求
                            on_demand::sync_tools(&mut req.tools, attr.session_id.as_deref());
                            // 回填本轮思考内容(DeepSeek 思考模式 + 工具调用要求原样回传)
                            if !reasoning_text.is_empty()
                                && let Some(first) = req.messages.iter_mut().rev().find(|m| {
                                    m.role == "assistant" && m.reasoning_content.is_none()
                                })
                            {
                                first.reasoning_content = Some(std::mem::take(&mut reasoning_text));
                            }
                            req.messages.extend(
                                hints::after_tool_hints(
                                    round,
                                    outcome.write_calls,
                                    wrote_todos,
                                    outcome.all_ok,
                                    outcome.denied,
                                    &attr.session_id,
                                    &mut todo_hint_sent,
                                    &mut todo_idle_rounds,
                                    verification_stop,
                                )
                                .await,
                            );
                            continue 'rounds;
                        }
                        // 未收到 Done，或预算检查期间暂缓了 Done：在这里最终收流。
                        if (!saw_done || defer_done) && stream_err.is_none() {
                            let _ = sink.send(StreamChunk::Done {
                                finish_reason: Some("stop".into()),
                                prompt_tokens: toks.0,
                                completion_tokens: toks.1,
                                total_tokens: toks.2,
                                reasoning_tokens: reasoning_toks,
                                cached_tokens: cache.cached_tokens,
                                cache_write_tokens: cache.cache_write_tokens,
                                uncached_input_tokens: cache.uncached_input_tokens,
                                cache_mode: cache.cache_mode,
                            });
                        }
                        return;
                    }
                    Ok(Err(e)) => {
                        let decision = failure::decide(
                            e,
                            &mut req,
                            &mut stream_options,
                            &request_id,
                            &started,
                            &spec,
                            &cand,
                            provider_name,
                            label,
                            masked,
                            &attr,
                            cand_cfg.cooldown_secs,
                        )
                        .await;
                        last_error = Some(decision.error.clone());
                        if failure::apply(
                            &decision,
                            &state,
                            &group,
                            &cand,
                            &mut cands,
                            &mut fallback_cand,
                        ) {
                            break;
                        }
                    }
                    // P2:连接阶段耗尽总预算——换 Key 也救不了「网络/中转站不响应」,直接收口。
                    Err(_elapsed) => {
                        last_error = Some(timeout_message(total_minutes));
                        break;
                    }
                }
            }

            let _ = sink.send(StreamChunk::Error {
                message: last_error
                    .unwrap_or_else(|| "所有 API Key 均不可用(可能全部被限流)".into()),
            });
            return;
        }
    };
    runner::launch(work, panic_sink, cancel_state, cancel_id, cancel_rx);
}
