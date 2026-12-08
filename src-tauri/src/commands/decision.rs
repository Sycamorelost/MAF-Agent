//! 需求决策 IPC:待处理列表、提交、自动决策、取消与偏好读写。

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::decision::{
    DecisionAnswer, DecisionMode, DecisionRecord, DecisionRequest, DecisionResolution,
    DecisionStore, auto_resolution_for, event_name, user_resolution, validate_answers,
};

/// 提交结果:`live=true` 表示原 run 被唤醒继续;`resume_text` 用于原 run 已中断时续跑。
#[derive(Debug, Clone, Serialize)]
pub struct DecisionSubmitResult {
    pub live: bool,
    pub status: String,
    pub summary: String,
    pub resume_text: Option<String>,
}

/// 决策偏好视图(global 为全局默认,session 为该会话覆盖,缺失 = 跟随全局)。
#[derive(Debug, Clone, Serialize)]
pub struct DecisionPolicyView {
    pub global: String,
    pub session: Option<String>,
}

/// 决策归属校验:决策严格属于会话,任何窗口/面板都只能操作自己会话的决策。
/// 不传 session_id 视为未声明归属(兼容旧调用),一旦传入就必须一致。
fn ensure_owner(request: &DecisionRequest, session_id: Option<&str>) -> Result<(), String> {
    match session_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(sid) if sid != request.session_id => Err("该决策不属于当前会话,已拒绝操作".into()),
        _ => Ok(()),
    }
}

fn request_of(record: &DecisionRecord) -> DecisionRequest {
    DecisionRequest {
        decision_id: record.decision_id.clone(),
        session_id: record.session_id.clone(),
        branch_id: record.branch_id.clone(),
        run_id: record.run_id.clone(),
        tool_call_id: record.tool_call_id.clone(),
        topic: record.topic.clone(),
        stage: record.stage.clone(),
        source: record.source.clone(),
        questions: record.questions.clone(),
        created: record.created.clone(),
    }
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

/// 无等待方(原 run 已中断)时由命令层补发解决事件,保证摘要立即更新。
fn emit_resolved(
    app: &AppHandle,
    request: &DecisionRequest,
    res: &DecisionResolution,
    status: &str,
) {
    let payload = crate::decision::DecisionEvent {
        kind: "resolved".into(),
        request: Some(request.clone()),
        record: Some(record_of(request, res, status)),
    };
    crate::diagnostics::safe_emit(app, &event_name(&request.session_id), payload);
}

/// 待处理决策:内存中的实时请求 + 重启后仍 pending 的持久化记录(按 id 去重)。
/// `branch_id` 为空 = 会话全量;前端始终传当前激活分支,保证卡片随分支隔离。
#[tauri::command]
pub async fn decision_pending(
    store: State<'_, DecisionStore>,
    session_id: String,
    branch_id: Option<String>,
) -> Result<Vec<DecisionRequest>, String> {
    let branch = branch_id.as_deref().filter(|b| !b.is_empty());
    let mut out = store.pending_for(&session_id, branch);
    let persisted = crate::db::decisions::pending_records(&session_id, branch).await?;
    for req in persisted {
        if !out.iter().any(|r| r.decision_id == req.decision_id) {
            out.push(req);
        }
    }
    Ok(out)
}

/// 最近已解决/取消的决策(会话底部摘要);按分支过滤。
#[tauri::command]
pub async fn decision_recent(
    session_id: String,
    limit: Option<u32>,
    branch_id: Option<String>,
) -> Result<Vec<DecisionRecord>, String> {
    let branch = branch_id.as_deref().filter(|b| !b.is_empty());
    crate::db::decisions::recent_records(&session_id, limit.unwrap_or(3), branch).await
}

/// 提交用户选择:答案校验 → 结果落库 → 唤醒原 run(或返回续跑文本)。
#[tauri::command]
pub async fn decision_submit(
    store: State<'_, DecisionStore>,
    app: AppHandle,
    decision_id: String,
    answers: Vec<DecisionAnswer>,
    note: Option<String>,
    session_id: Option<String>,
) -> Result<DecisionSubmitResult, String> {
    let note = note.unwrap_or_default();
    let record = crate::db::decisions::load(&decision_id).await?;
    if let Some(rec) = &record
        && rec.status != "pending"
    {
        // 重复提交/迟到事件:幂等返回既有结果,不改写已落库的决策事实。
        return Ok(DecisionSubmitResult {
            live: false,
            status: rec.status.clone(),
            summary: rec.summary.clone(),
            resume_text: None,
        });
    }
    let live_request = store.request(&decision_id);
    let request = live_request
        .clone()
        .or_else(|| record.as_ref().map(request_of))
        .ok_or_else(|| "决策请求不存在或已过期".to_string())?;
    ensure_owner(&request, session_id.as_deref())?;
    let (answers, note) = validate_answers(&request, &answers, &note)?;
    let res = user_resolution(&request, answers, &note);
    let changed = crate::db::decisions::save_resolution(&decision_id, &res, "resolved").await?;
    if !changed {
        // 并发提交输给了另一次提交:读回真实结果。
        let rec = crate::db::decisions::load(&decision_id)
            .await?
            .ok_or_else(|| "决策记录读取失败".to_string())?;
        return Ok(DecisionSubmitResult {
            live: false,
            status: rec.status.clone(),
            summary: rec.summary,
            resume_text: None,
        });
    }
    // 待决策计数已变化,推送状态岛刷新
    crate::commands::island::emit_update(&app);
    let live = store.resolve(&decision_id, res.clone());
    if live {
        return Ok(DecisionSubmitResult {
            live: true,
            status: "resolved".into(),
            summary: res.summary,
            resume_text: None,
        });
    }
    emit_resolved(&app, &request, &res, "resolved");
    let resume_text = format!(
        "{}\n\n原任务在等待决策时已中断,请基于以上选择继续完成剩余工作,不要再次询问同一问题。",
        res.summary
    );
    Ok(DecisionSubmitResult {
        live: false,
        status: "resolved".into(),
        summary: res.summary,
        resume_text: Some(resume_text),
    })
}

/// 由你决定:task = 仅本次任务,session = 本会话后续同类问题都不再询问。
#[tauri::command]
pub async fn decision_auto(
    store: State<'_, DecisionStore>,
    app: AppHandle,
    session_id: String,
    decision_id: Option<String>,
    scope: String,
) -> Result<DecisionSubmitResult, String> {
    let scope = scope.trim().to_string();
    if scope != "task" && scope != "session" {
        return Err("scope 只能是 task 或 session".into());
    }
    let id = decision_id.clone();
    let record = match id.as_deref() {
        Some(id) => crate::db::decisions::load(id).await?,
        None => None,
    };
    let live_request = id.as_deref().and_then(|id| store.request(id));
    let request = live_request
        .clone()
        .or_else(|| record.as_ref().map(request_of));
    if let Some(req) = &request
        && req.session_id != session_id
    {
        return Err("该决策不属于当前会话,已拒绝操作".into());
    }

    if scope == "session" {
        crate::decision::policy::set_session_mode(&session_id, Some(DecisionMode::Auto))?;
    }
    let Some(request) = request else {
        return Ok(DecisionSubmitResult {
            live: false,
            status: "resolved".into(),
            summary: if scope == "session" {
                "已设置:本会话不再询问需求决策。".into()
            } else {
                "本次任务由模型决定。".into()
            },
            resume_text: None,
        });
    };
    if scope == "task" {
        store.mark_run_auto(&request.run_id);
    }
    let note = if scope == "session" {
        "本会话后续同类问题不再询问"
    } else {
        "本次任务由模型决定"
    };
    let res = auto_resolution_for(&request, note);
    let changed =
        crate::db::decisions::save_resolution(&request.decision_id, &res, "resolved").await?;
    if !changed {
        let rec = crate::db::decisions::load(&request.decision_id)
            .await?
            .ok_or_else(|| "决策记录读取失败".to_string())?;
        return Ok(DecisionSubmitResult {
            live: false,
            status: rec.status,
            summary: rec.summary,
            resume_text: None,
        });
    }
    // 待决策计数已变化,推送状态岛刷新
    crate::commands::island::emit_update(&app);
    let live = store.resolve(&request.decision_id, res.clone());
    if !live {
        emit_resolved(&app, &request, &res, "resolved");
    }
    Ok(DecisionSubmitResult {
        live,
        status: "resolved".into(),
        summary: res.summary.clone(),
        resume_text: if live {
            None
        } else {
            Some(format!(
                "{}\n\n原任务在等待决策时已中断,请按上述方案继续完成剩余工作。",
                res.summary
            ))
        },
    })
}

/// 取消等待并结束本次任务(写入 cancelled 结果,不留永久 pending)。
#[tauri::command]
pub async fn decision_cancel(
    store: State<'_, DecisionStore>,
    app: AppHandle,
    decision_id: String,
    session_id: Option<String>,
) -> Result<(), String> {
    let record = crate::db::decisions::load(&decision_id).await?;
    if record.as_ref().is_some_and(|r| r.status != "pending") {
        return Ok(());
    }
    let live_request = store.request(&decision_id);
    let request = live_request
        .clone()
        .or_else(|| record.as_ref().map(request_of))
        .ok_or_else(|| "决策请求不存在或已过期".to_string())?;
    ensure_owner(&request, session_id.as_deref())?;
    let res = DecisionResolution {
        resolution: "cancelled".into(),
        answers: Vec::new(),
        note: String::new(),
        summary: "用户取消了本次需求决策,任务已停止。".into(),
        resolved: chrono::Local::now().to_rfc3339(),
    };
    crate::db::decisions::save_resolution(&decision_id, &res, "cancelled").await?;
    // 待决策计数已变化,推送状态岛刷新
    crate::commands::island::emit_update(&app);
    let live = store.resolve(&decision_id, res.clone());
    if !live {
        emit_resolved(&app, &request, &res, "cancelled");
    }
    Ok(())
}

/// 读取偏好:全局默认 + 当前会话覆盖。
#[tauri::command]
pub async fn decision_get_policy(session_id: Option<String>) -> Result<DecisionPolicyView, String> {
    let session = session_id
        .as_deref()
        .and_then(crate::decision::policy::session_mode)
        .map(|m| m.as_str().to_string());
    Ok(DecisionPolicyView {
        global: crate::decision::policy::global_mode().as_str().into(),
        session,
    })
}

/// 保存偏好:传 session_id = 会话覆盖;不传 = 全局默认。mode=smart 可用于恢复询问。
#[tauri::command]
pub async fn decision_set_policy(session_id: Option<String>, mode: String) -> Result<(), String> {
    let parsed =
        DecisionMode::parse(&mode).ok_or_else(|| "mode 只能是 smart 或 auto".to_string())?;
    if let Some(sid) = session_id {
        return crate::decision::policy::set_session_mode(
            &sid,
            if parsed == DecisionMode::Smart {
                None
            } else {
                Some(parsed)
            },
        );
    }
    let mut s = crate::settings::load();
    s.decision_mode = parsed.as_str().into();
    crate::settings::save(&s)
}

#[cfg(test)]
mod tests {
    use super::ensure_owner;
    use crate::decision::DecisionRequest;

    fn request() -> DecisionRequest {
        DecisionRequest {
            decision_id: "d-1".into(),
            session_id: "s-1".into(),
            branch_id: "main".into(),
            run_id: "r-1".into(),
            tool_call_id: "t-1".into(),
            topic: "测试".into(),
            stage: "planning".into(),
            source: "model".into(),
            questions: Vec::new(),
            created: "2026-01-01T00:00:00+08:00".into(),
        }
    }

    #[test]
    fn owner_check_rejects_cross_session_operations() {
        let req = request();
        assert!(ensure_owner(&req, Some("s-1")).is_ok());
        assert!(ensure_owner(&req, Some("s-2")).is_err());
        // 未声明归属(旧调用)保持兼容
        assert!(ensure_owner(&req, None).is_ok());
        assert!(ensure_owner(&req, Some("  ")).is_ok());
    }
}
