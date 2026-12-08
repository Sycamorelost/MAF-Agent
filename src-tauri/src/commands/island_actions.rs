//! 状态岛「快捷操作」:把对话里需要人来处理的事项搬到岛上直接操作。
//!
//! 三类事项:
//! - 待决策(decisions.status='pending'):带题目与选项,单题决策可直接在岛上点选提交;
//! - 待审批(MCP 工具调用):允许 / 拒绝;
//! - 进行中 / 待处理任务:一键跳回所属会话。
//!
//! 数据量都很小(各限制几条),供状态岛展开时轮询使用。

use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::decision::DecisionQuestion;
use crate::mcp::{ApprovalRisk, ApprovalStore};

/// 一条待决策事项。
#[derive(Debug, Clone, Serialize)]
pub struct ActionDecision {
    pub decision_id: String,
    pub session_id: String,
    pub session_title: String,
    pub topic: String,
    pub questions: Vec<DecisionQuestion>,
}

/// 一条待审批事项。
#[derive(Debug, Clone, Serialize)]
pub struct ActionApproval {
    pub approval_id: String,
    pub server_name: String,
    pub tool_name: String,
    pub risk: ApprovalRisk,
    pub reason: String,
}

/// 一条进行中 / 待处理任务。
#[derive(Debug, Clone, Serialize)]
pub struct ActionTask {
    pub id: String,
    pub session_id: String,
    pub title: String,
    pub status: String,
}

/// 快捷操作聚合(状态岛面板一次拉取)。
#[derive(Debug, Clone, Serialize)]
pub struct IslandActions {
    pub decisions: Vec<ActionDecision>,
    pub approvals: Vec<ActionApproval>,
    pub tasks: Vec<ActionTask>,
}

/// 待决策:库内 pending 记录(实时请求落库后同样在库内,不会漏)。
fn pending_decisions(conn: &Connection) -> Vec<ActionDecision> {
    let Ok(mut st) = conn.prepare(
        "SELECT d.decision_id, d.session_id, COALESCE(s.title, ''), d.topic, d.questions
         FROM decisions d LEFT JOIN sessions s ON s.id = d.session_id
         WHERE d.status = 'pending' ORDER BY d.created DESC LIMIT 4",
    ) else {
        return Vec::new();
    };
    let rows = st.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
        ))
    });
    let Ok(rows) = rows else { return Vec::new() };
    rows.filter_map(|r| r.ok())
        .filter_map(|(id, sid, title, topic, questions)| {
            let parsed: Vec<DecisionQuestion> = serde_json::from_str(&questions).ok()?;
            Some(ActionDecision {
                decision_id: id,
                session_id: sid,
                session_title: title,
                topic,
                questions: parsed,
            })
        })
        .collect()
}

/// 进行中 / 待处理任务(最多 5 条,已归档会话不展示)。
fn active_tasks(conn: &Connection) -> Vec<ActionTask> {
    let Ok(mut st) = conn.prepare(
        "SELECT t.id, t.session_id, t.title, t.status
         FROM tasks t JOIN sessions s ON s.id = t.session_id
         WHERE t.status IN ('running', 'pending') AND s.archived = 0
         ORDER BY CASE t.status WHEN 'running' THEN 0 ELSE 1 END, t.updated DESC
         LIMIT 5",
    ) else {
        return Vec::new();
    };
    let rows = st.query_map([], |r| {
        Ok(ActionTask {
            id: r.get(0)?,
            session_id: r.get(1)?,
            title: r.get(2)?,
            status: r.get(3)?,
        })
    });
    let Ok(rows) = rows else { return Vec::new() };
    rows.filter_map(|r| r.ok()).collect()
}

/// 拉取状态岛快捷操作清单。
#[tauri::command]
pub async fn island_actions(approvals: State<'_, ApprovalStore>) -> Result<IslandActions, String> {
    let pendings = approvals.pending_details().await;
    let (decisions, tasks) = {
        let conn = super::island_store::lock()?;
        (pending_decisions(&conn), active_tasks(&conn))
    };
    let approvals = pendings
        .into_iter()
        .take(5)
        .map(|r| ActionApproval {
            approval_id: r.approval_id,
            server_name: r.server_name,
            tool_name: r.tool_name,
            risk: r.risk,
            reason: r.reason,
        })
        .collect();
    Ok(IslandActions {
        decisions,
        approvals,
        tasks,
    })
}

/// 打开主窗并跳到「外观」设置页(状态岛快捷方式在那里维护)。
#[tauri::command]
pub fn island_open_settings(app: AppHandle) -> Result<(), String> {
    crate::show_main_window(&app);
    let _ = app.emit_to(
        "main",
        "navigate-to-settings",
        serde_json::json!({ "tab": "appearance" }),
    );
    Ok(())
}

/// 从状态岛跳回某个会话:显示主窗 → 只向主窗广播导航事件(不惊扰其它窗口)。
#[tauri::command]
pub fn island_open_session(app: AppHandle, session_id: String) -> Result<(), String> {
    crate::show_main_window(&app);
    let _ = app.emit_to(
        "main",
        "navigate-to-session",
        serde_json::json!({ "sessionId": session_id }),
    );
    Ok(())
}
