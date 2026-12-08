//! `request_user_decision` 工具执行:暂停等待、自动决策与续跑结果回填。
//!
//! 主路径 = 暂停当前工具轮次 → 用户提交 → 决策结果先落库 → 结构化结果回填 →
//! 原 ChatRun 继续下一模型轮次。取消/超时时写入 cancelled 结果并唤醒等待方,
//! 不留永久 pending。

use std::time::{Duration, Instant};

use serde::Serialize;

use crate::cancel::CancelFlag;
use crate::commands::provider::chat::run::RunSink;
use crate::provider::StreamChunk;

use super::policy;
use super::{
    DecisionAnswer, DecisionRecord, DecisionRequest, DecisionResolution, DecisionStore,
    normalize_request, summary_text,
};

/// 会话决策事件前缀(GET 前端按会话订阅)。
pub fn event_name(session_id: &str) -> String {
    format!("session-decision-{session_id}")
}

/// 事件负载:pending 只带 request;resolved 同时带持久化记录。
#[derive(Debug, Clone, Serialize)]
pub struct DecisionEvent {
    pub kind: String,
    pub request: Option<DecisionRequest>,
    pub record: Option<DecisionRecord>,
}

/// 工具执行结果;`waited` 为人工等待时长,不计入工具耗时统计。
pub struct DecisionToolOutcome {
    pub content: String,
    pub ok: bool,
    pub cancelled: bool,
    pub waited: Duration,
}

fn record_of(request: &DecisionRequest, res: &DecisionResolution, status: &str) -> DecisionRecord {
    DecisionRecord {
        decision_id: request.decision_id.clone(),
        session_id: request.session_id.clone(),
        branch_id: request.branch_id.clone(),
        run_id: request.run_id.clone(),
        tool_call_id: request.tool_call_id.clone(),
        topic: request.topic.clone(),
        stage: request.stage.clone(),
        source: request.source.clone(),
        questions: request.questions.clone(),
        answers: res.answers.clone(),
        note: res.note.clone(),
        status: status.to_string(),
        resolution: res.resolution.clone(),
        summary: res.summary.clone(),
        created: request.created.clone(),
        resolved: Some(res.resolved.clone()),
    }
}

fn emit(
    app: &tauri::AppHandle,
    request: &DecisionRequest,
    kind: &str,
    record: Option<DecisionRecord>,
) {
    let payload = DecisionEvent {
        kind: kind.to_string(),
        request: Some(request.clone()),
        record,
    };
    crate::diagnostics::safe_emit(app, &event_name(&request.session_id), payload);
}

/// 面向模型的结构化结果。需求决策不构成工具授权,提示语里必须写清。
fn user_content(request: &DecisionRequest, res: &DecisionResolution) -> String {
    serde_json::json!({
        "decision_id": request.decision_id,
        "status": "resolved",
        "resolution": res.resolution,
        "answers": res.answers,
        "note": res.note,
        "instruction": "用户已完成需求决策。按上述选择继续执行,不要再次询问同一问题。需求决策不代表工具授权,写文件、执行命令等仍按原审批策略处理。",
    })
    .to_string()
}

fn auto_content(request: &DecisionRequest) -> String {
    serde_json::json!({
        "decision_id": request.decision_id,
        "status": "resolved",
        "resolution": "auto_decide",
        "instruction": "当前任务/会话已启用自动决策:请自行选择最合理方案,在回复中简要说明采用的假设,然后继续执行;不要再调用 request_user_decision。",
    })
    .to_string()
}

fn cancelled_resolution(reason: &str) -> DecisionResolution {
    DecisionResolution {
        resolution: "cancelled".into(),
        answers: Vec::new(),
        note: String::new(),
        summary: reason.to_string(),
        resolved: chrono::Local::now().to_rfc3339(),
    }
}

fn auto_resolution(request: &DecisionRequest, scope_note: &str) -> DecisionResolution {
    DecisionResolution {
        resolution: "auto_decide".into(),
        answers: Vec::new(),
        note: scope_note.to_string(),
        summary: summary_text(request, "auto_decide", &[], scope_note),
        resolved: chrono::Local::now().to_rfc3339(),
    }
}

async fn persist(app: &tauri::AppHandle, request: &DecisionRequest) {
    if let Err(e) = crate::db::decisions::save_pending(request).await {
        log::warn!("决策请求落库失败(卡片仍可用): {e}");
    }
    // 待决策计数已变化,推送状态岛刷新
    crate::commands::island::emit_update(app);
}

async fn persist_resolution(
    app: &tauri::AppHandle,
    request: &DecisionRequest,
    res: &DecisionResolution,
    status: &str,
) {
    if let Err(e) = crate::db::decisions::save_resolution(&request.decision_id, res, status).await {
        log::warn!("决策结果落库失败: {e}");
    }
    // 待决策计数已变化,推送状态岛刷新
    crate::commands::island::emit_update(app);
}

/// 创建请求时捕获当前激活分支:决策卡与摘要随分支隔离,避免分支 A 的卡片
/// 出现在分支 B。读不到分支时归入 main,不影响会话这一硬边界。
async fn active_branch_of(session_id: &str) -> String {
    if !crate::db::is_initialized() {
        return "main".into();
    }
    let sid = session_id.to_string();
    crate::db::with_conn_blocking(move |conn| crate::db::sessions::active_branch_on(conn, &sid))
        .await
        .unwrap_or_else(|_| "main".into())
}

/// 执行一次 `request_user_decision` 调用。
///
/// `store = None`(子代理等无用户上下文的调用方)按自动决策处理,不创建 pending。
#[allow(clippy::too_many_arguments)]
pub async fn handle_tool_call(
    app: &tauri::AppHandle,
    store: Option<&DecisionStore>,
    session_id: Option<&str>,
    run_id: &str,
    tool_call_id: &str,
    args: &serde_json::Value,
    sink: &RunSink,
    cancel: &CancelFlag,
    deadline: Instant,
) -> DecisionToolOutcome {
    let fail = |msg: String| DecisionToolOutcome {
        content: msg,
        ok: false,
        cancelled: false,
        waited: Duration::ZERO,
    };
    let Some(sid) = session_id else {
        return fail(
            "需求决策只能在会话中发起:当前调用没有会话上下文,请直接选择合理方案继续。".into(),
        );
    };
    let mut request = match normalize_request(args, sid, run_id, tool_call_id) {
        Ok(r) => r,
        Err(e) => return fail(format!("request_user_decision 参数不合法: {e}")),
    };
    request.branch_id = active_branch_of(sid).await;
    let Some(store) = store else {
        return DecisionToolOutcome {
            content: auto_content(&request),
            ok: true,
            cancelled: false,
            waited: Duration::ZERO,
        };
    };
    let mode = policy::effective_mode(
        store.run_mode(run_id),
        policy::session_mode(sid),
        policy::global_mode(),
    );
    if mode == policy::DecisionMode::Auto {
        let res = auto_resolution(&request, "");
        persist_resolution(app, &request, &res, "resolved").await;
        emit(
            app,
            &request,
            "resolved",
            Some(record_of(&request, &res, "resolved")),
        );
        return DecisionToolOutcome {
            content: auto_content(&request),
            ok: true,
            cancelled: false,
            waited: Duration::ZERO,
        };
    }

    persist(app, &request).await;
    // 恢复的 run 会重新发起请求:把同一会话同一分支旧 run 的遗留 pending 置为已取代,
    // 避免前端同时看到两张无法解决的卡片;其他分支的卡片互不影响。
    crate::db::decisions::cancel_stale(sid, &request.branch_id, &request.decision_id).await;
    let rx = store.register(request.clone());
    emit(app, &request, "pending", None);

    let started = Instant::now();
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    tick.tick().await; // 跳过立即首 tick
    tokio::pin!(rx);
    loop {
        tokio::select! {
            received = &mut rx => {
                let waited = started.elapsed();
                match received {
                    Ok(res) if res.resolution == "cancelled" => {
                        emit(app, &request, "resolved", Some(record_of(&request, &res, "cancelled")));
                        return DecisionToolOutcome {
                            content: "用户取消了本次需求决策,任务已停止。".into(),
                            ok: false,
                            cancelled: true,
                            waited,
                        };
                    }
                    Ok(res) => {
                        emit(app, &request, "resolved", Some(record_of(&request, &res, "resolved")));
                        return DecisionToolOutcome {
                            content: user_content(&request, &res),
                            ok: true,
                            cancelled: false,
                            waited,
                        };
                    }
                    Err(_) => {
                        // sender 被丢弃(应用退出/会话清理):按取消收口,不留 pending。
                        return DecisionToolOutcome {
                            content: "等待需求决策的通道已关闭,任务已停止。".into(),
                            ok: false,
                            cancelled: true,
                            waited,
                        };
                    }
                }
            }
            _ = cancel.cancelled() => {
                let res = cancelled_resolution("用户停止生成,待决策已取消。");
                persist_resolution(app, &request, &res, "cancelled").await;
                store.resolve(&request.decision_id, res.clone());
                emit(app, &request, "resolved", Some(record_of(&request, &res, "cancelled")));
                return DecisionToolOutcome {
                    content: "用户停止生成,该需求决策已取消。".into(),
                    ok: false,
                    cancelled: true,
                    waited: started.elapsed(),
                };
            }
            _ = tokio::time::sleep_until(tokio::time::Instant::from_std(deadline)) => {
                let res = cancelled_resolution("等待需求决策超出本轮总时长预算,任务已停止。");
                persist_resolution(app, &request, &res, "cancelled").await;
                store.resolve(&request.decision_id, res.clone());
                emit(app, &request, "resolved", Some(record_of(&request, &res, "cancelled")));
                return DecisionToolOutcome {
                    content: "等待需求决策超出本轮总时长预算,任务已停止。".into(),
                    ok: false,
                    cancelled: true,
                    waited: started.elapsed(),
                };
            }
            _ = tick.tick() => {
                let _ = sink.send(StreamChunk::Heartbeat {
                    phase: "tool".into(),
                    elapsed_ms: started.elapsed().as_millis() as u64,
                });
            }
        }
    }
}

/// 供命令层构建「用户已选」结果(摘要与工具结果使用同一份文本)。
pub fn user_resolution(
    request: &DecisionRequest,
    answers: Vec<DecisionAnswer>,
    note: &str,
) -> DecisionResolution {
    DecisionResolution {
        summary: summary_text(request, "user", &answers, note),
        resolution: "user".into(),
        answers,
        note: note.to_string(),
        resolved: chrono::Local::now().to_rfc3339(),
    }
}

/// 供命令层构建「由你决定/自动决策」结果。
pub fn auto_resolution_for(request: &DecisionRequest, note: &str) -> DecisionResolution {
    auto_resolution(request, note)
}
