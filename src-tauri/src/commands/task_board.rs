//! N1:任务中心(跨会话任务归集)。
//!
//! 聚合 tasks + sessions + projects,外加待审批 / 待决策计数;
//! 不新建运行表,子代理信息仍由 journal / receipt 提供。

use rusqlite::Connection;
use serde::Serialize;
use tauri::State;

use crate::db;
use crate::mcp::ApprovalStore;

#[derive(Serialize)]
pub struct BoardTask {
    pub id: String,
    pub session_id: String,
    pub session_title: String,
    pub project_name: Option<String>,
    pub title: String,
    pub goal: String,
    pub status: String,
    /// '' / planning / executing / verifying
    pub phase: String,
    pub priority: String,
    /// approval / decision / error;空 = 未阻塞
    pub blocked: Option<String>,
    /// 截止时间(RFC3339);空 = 无
    pub deadline: Option<String>,
    pub updated: String,
    pub steps_total: u32,
    pub steps_done: u32,
}

#[derive(Serialize)]
pub struct BoardData {
    pub tasks: Vec<BoardTask>,
    /// 符合条件的任务总数(未截断);tasks 最多 300 条
    pub total: usize,
    /// 全局待审批数(内存队列;不区分会话)
    pub pending_approvals: usize,
    /// 待处理决策数(库内 pending)
    pub pending_decisions: i64,
}

fn opt_nonempty(v: Option<String>) -> Option<String> {
    v.filter(|s| !s.trim().is_empty())
}

fn step_counts(plan: Option<&str>) -> (u32, u32) {
    let Some(v) = plan.and_then(|p| serde_json::from_str::<serde_json::Value>(p).ok()) else {
        return (0, 0);
    };
    let steps = v
        .get("steps")
        .and_then(|s| s.as_array())
        .cloned()
        .unwrap_or_default();
    let total = steps.len() as u32;
    let done = steps
        .iter()
        .filter(|s| s.get("status").and_then(|x| x.as_str()) == Some("completed"))
        .count() as u32;
    (total, done)
}

fn list_tasks(conn: &Connection) -> Result<Vec<BoardTask>, String> {
    let mut st = conn
        .prepare(
            "SELECT t.id, t.session_id, s.title, p.name, t.title, t.goal, t.status, t.phase,
                    t.priority, t.blocked, t.deadline, t.updated, t.plan
             FROM tasks t
             JOIN sessions s ON s.id = t.session_id
             LEFT JOIN projects p ON p.id = s.project_id
             WHERE t.status <> 'cancelled' AND s.archived = 0
             ORDER BY CASE t.status WHEN 'running' THEN 0 WHEN 'pending' THEN 1
                                  WHEN 'paused' THEN 2 ELSE 3 END,
                      t.updated DESC
             LIMIT 300",
        )
        .map_err(|e| format!("任务中心查询失败: {e}"))?;
    let rows = st
        .query_map([], |r| {
            let plan: Option<String> = r.get(12)?;
            let (total, done) = step_counts(plan.as_deref());
            Ok(BoardTask {
                id: r.get(0)?,
                session_id: r.get(1)?,
                session_title: r.get(2)?,
                project_name: r.get(3)?,
                title: r.get(4)?,
                goal: r.get(5)?,
                status: r.get(6)?,
                phase: r.get(7)?,
                priority: r.get(8)?,
                blocked: opt_nonempty(r.get(9)?),
                deadline: opt_nonempty(r.get(10)?),
                updated: r.get(11)?,
                steps_total: total,
                steps_done: done,
            })
        })
        .map_err(|e| format!("任务中心读取失败: {e}"))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("任务中心行解析失败: {e}"))?);
    }
    Ok(out)
}

fn count_tasks(conn: &Connection) -> Result<usize, String> {
    conn.query_row(
        "SELECT COUNT(*) FROM tasks t
         JOIN sessions s ON s.id = t.session_id
         WHERE t.status <> 'cancelled' AND s.archived = 0",
        [],
        |r| r.get::<_, i64>(0),
    )
    .map(|n| n.max(0) as usize)
    .map_err(|e| format!("任务中心计数失败: {e}"))
}

/// 任务中心:跨会话任务 + 待审批 / 待决策计数。
#[tauri::command]
pub async fn task_board_list(approvals: State<'_, ApprovalStore>) -> Result<BoardData, String> {
    let pending_decisions: i64 = {
        let conn = db::conn()
            .lock()
            .map_err(|e| format!("db lock 失败: {e}"))?;
        conn.query_row(
            "SELECT COUNT(*) FROM decisions WHERE status='pending'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0)
    };
    let (tasks, total) = {
        let conn = db::conn()
            .lock()
            .map_err(|e| format!("db lock 失败: {e}"))?;
        let total = count_tasks(&conn)?;
        (list_tasks(&conn)?, total)
    };
    Ok(BoardData {
        tasks,
        total,
        pending_approvals: approvals.pending_len().await,
        pending_decisions,
    })
}
