//! 需求决策的持久化:请求快照 + 结果(先落库,再唤醒等待方)。
//!
//! 一条记录 = 一次决策事实(问题、候选、答案、补充、状态、关联 run/tool_call),
//! 消息流摘要、恢复视图与审计都从本表派生,不在别处再存一份。

use rusqlite::Connection;

use crate::decision::{
    DecisionAnswer, DecisionQuestion, DecisionRecord, DecisionRequest, DecisionResolution,
};

fn now() -> String {
    chrono::Local::now().to_rfc3339()
}

/// 写入待决策请求;同一 decision_id 重复写入被忽略。
pub fn insert_pending(conn: &Connection, req: &DecisionRequest) -> Result<(), String> {
    let questions = serde_json::to_string(&req.questions).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT OR IGNORE INTO decisions(
           decision_id, session_id, branch_id, run_id, tool_call_id, topic, stage, source,
           questions, answers, note, status, resolution, summary, created, resolved)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, '[]', '', 'pending', '', '', ?10, NULL)",
        rusqlite::params![
            req.decision_id,
            req.session_id,
            req.branch_id,
            req.run_id,
            req.tool_call_id,
            req.topic,
            req.stage,
            req.source,
            questions,
            req.created,
        ],
    )
    .map_err(|e| format!("决策请求落库失败: {e}"))?;
    Ok(())
}

/// 把 pending 记录迁移到终态;已是终态时返回 false(重复提交幂等)。
pub fn resolve(
    conn: &Connection,
    decision_id: &str,
    res: &DecisionResolution,
    status: &str,
) -> Result<bool, String> {
    let answers = serde_json::to_string(&res.answers).map_err(|e| e.to_string())?;
    let n = conn
        .execute(
            "UPDATE decisions SET answers=?2, note=?3, status=?4, resolution=?5,
                    summary=?6, resolved=?7
             WHERE decision_id=?1 AND status='pending'",
            rusqlite::params![
                decision_id,
                answers,
                res.note,
                status,
                res.resolution,
                res.summary,
                res.resolved,
            ],
        )
        .map_err(|e| format!("决策结果落库失败: {e}"))?;
    Ok(n > 0)
}

fn row_to_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<DecisionRecord> {
    let questions: String = row.get("questions")?;
    let answers: String = row.get("answers")?;
    Ok(DecisionRecord {
        decision_id: row.get("decision_id")?,
        session_id: row.get("session_id")?,
        // V48 之前的记录没有 branch_id,按主分支处理。
        branch_id: row
            .get::<_, Option<String>>("branch_id")?
            .unwrap_or_else(|| "main".into()),
        run_id: row.get("run_id")?,
        tool_call_id: row.get("tool_call_id")?,
        topic: row.get("topic")?,
        stage: row.get("stage")?,
        source: row.get("source")?,
        questions: serde_json::from_str::<Vec<DecisionQuestion>>(&questions).unwrap_or_default(),
        answers: serde_json::from_str::<Vec<DecisionAnswer>>(&answers).unwrap_or_default(),
        note: row.get("note")?,
        status: row.get("status")?,
        resolution: row.get("resolution")?,
        summary: row.get("summary")?,
        created: row.get("created")?,
        resolved: row.get("resolved")?,
    })
}

const COLUMNS: &str =
    "decision_id, session_id, branch_id, run_id, tool_call_id, topic, stage, source,
                       questions, answers, note, status, resolution, summary, created, resolved";

pub fn get(conn: &Connection, decision_id: &str) -> Result<Option<DecisionRecord>, String> {
    let sql = format!("SELECT {COLUMNS} FROM decisions WHERE decision_id=?1");
    conn.query_row(&sql, [decision_id], row_to_record)
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(format!("读取决策记录失败: {other}")),
        })
}

/// 某会话(可选分支)仍处于 pending 的记录(应用重启后用于恢复卡片)。
/// `branch_id` 为 None 时不限分支(会话清理/管理场景)。
pub fn pending_for(
    conn: &Connection,
    session_id: &str,
    branch_id: Option<&str>,
) -> Result<Vec<DecisionRequest>, String> {
    let sql = format!(
        "SELECT {COLUMNS} FROM decisions
         WHERE session_id=?1 AND status='pending' AND (?2 IS NULL OR branch_id=?2)
         ORDER BY created ASC"
    );
    let mut st = conn
        .prepare(&sql)
        .map_err(|e| format!("读取待决策失败: {e}"))?;
    let rows = st
        .query_map(rusqlite::params![session_id, branch_id], row_to_record)
        .map_err(|e| format!("读取待决策失败: {e}"))?;
    let mut out = Vec::new();
    for r in rows {
        let rec = r.map_err(|e| format!("待决策行解析失败: {e}"))?;
        out.push(DecisionRequest {
            decision_id: rec.decision_id,
            session_id: rec.session_id,
            branch_id: rec.branch_id,
            run_id: rec.run_id,
            tool_call_id: rec.tool_call_id,
            topic: rec.topic,
            stage: rec.stage,
            source: rec.source,
            questions: rec.questions,
            created: rec.created,
        });
    }
    Ok(out)
}

/// 最近已解决/取消的决策(会话底部摘要用),可按分支过滤。
pub fn recent(
    conn: &Connection,
    session_id: &str,
    limit: u32,
    branch_id: Option<&str>,
) -> Result<Vec<DecisionRecord>, String> {
    let sql = format!(
        "SELECT {COLUMNS} FROM decisions
         WHERE session_id=?1 AND status<>'pending' AND (?3 IS NULL OR branch_id=?3)
         ORDER BY resolved DESC, created DESC LIMIT ?2"
    );
    let mut st = conn
        .prepare(&sql)
        .map_err(|e| format!("读取决策摘要失败: {e}"))?;
    let rows = st
        .query_map(
            rusqlite::params![session_id, limit.clamp(1, 20), branch_id],
            row_to_record,
        )
        .map_err(|e| format!("读取决策摘要失败: {e}"))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("决策摘要行解析失败: {e}"))?);
    }
    Ok(out)
}

/// 同一会话同一分支只保留一张待决策卡:旧 run 遗留的 pending 标为已取代。
/// 其他分支的待决策不受影响。
pub fn cancel_stale_pending(
    conn: &Connection,
    session_id: &str,
    branch_id: &str,
    keep_id: &str,
) -> Result<usize, String> {
    let n = conn
        .execute(
            "UPDATE decisions SET status='cancelled', resolution='cancelled',
                    resolved=?4, summary='已被新的决策请求取代,本条已取消。'
             WHERE session_id=?1 AND branch_id=?2 AND status='pending' AND decision_id<>?3",
            rusqlite::params![session_id, branch_id, keep_id, now()],
        )
        .map_err(|e| format!("清理遗留待决策失败: {e}"))?;
    Ok(n)
}

/// 取出某会话全部待决策记录并标记取消(应用退出/会话清理兜底)。
pub fn cancel_pending_for(conn: &Connection, session_id: &str) -> Result<usize, String> {
    let n = conn
        .execute(
            "UPDATE decisions SET status='cancelled', resolution='cancelled',
                    resolved=?2, summary='等待期间会话已结束,决策已取消。'
             WHERE session_id=?1 AND status='pending'",
            rusqlite::params![session_id, now()],
        )
        .map_err(|e| format!("取消待决策失败: {e}"))?;
    Ok(n)
}

// ---------- 异步包装(全局连接走阻塞线程池) ----------

pub async fn load(decision_id: &str) -> Result<Option<DecisionRecord>, String> {
    if !crate::db::is_initialized() {
        return Ok(None);
    }
    let id = decision_id.to_string();
    crate::db::with_conn_blocking(move |conn| get(conn, &id)).await
}

pub async fn save_pending(req: &DecisionRequest) -> Result<(), String> {
    if !crate::db::is_initialized() {
        return Ok(());
    }
    let req = req.clone();
    crate::db::with_conn_blocking(move |conn| insert_pending(conn, &req)).await
}

pub async fn save_resolution(
    decision_id: &str,
    res: &DecisionResolution,
    status: &str,
) -> Result<bool, String> {
    if !crate::db::is_initialized() {
        return Ok(true);
    }
    let id = decision_id.to_string();
    let res = res.clone();
    let status = status.to_string();
    crate::db::with_conn_blocking(move |conn| resolve(conn, &id, &res, &status)).await
}

pub async fn pending_records(
    session_id: &str,
    branch_id: Option<&str>,
) -> Result<Vec<DecisionRequest>, String> {
    if !crate::db::is_initialized() {
        return Ok(Vec::new());
    }
    let sid = session_id.to_string();
    let branch = branch_id.map(str::to_string);
    crate::db::with_conn_blocking(move |conn| pending_for(conn, &sid, branch.as_deref())).await
}

pub async fn recent_records(
    session_id: &str,
    limit: u32,
    branch_id: Option<&str>,
) -> Result<Vec<DecisionRecord>, String> {
    if !crate::db::is_initialized() {
        return Ok(Vec::new());
    }
    let sid = session_id.to_string();
    let branch = branch_id.map(str::to_string);
    crate::db::with_conn_blocking(move |conn| recent(conn, &sid, limit, branch.as_deref())).await
}

pub async fn cancel_stale(session_id: &str, branch_id: &str, keep_id: &str) {
    if !crate::db::is_initialized() {
        return;
    }
    let sid = session_id.to_string();
    let branch = branch_id.to_string();
    let keep = keep_id.to_string();
    if let Err(e) =
        crate::db::with_conn_blocking(move |conn| cancel_stale_pending(conn, &sid, &branch, &keep))
            .await
    {
        log::warn!("清理遗留待决策失败: {e}");
    }
}
#[cfg(test)]
#[path = "decisions_tests.rs"]
mod tests;
