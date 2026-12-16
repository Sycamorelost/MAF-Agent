#![allow(dead_code)]

//! 任务领域模型(V25 / D8):目标级任务 + 步骤计划(plan JSON)。
//!
//! 与 todos 的分工:tasks 是用户可见的「目标级」卡片(标题/目标/状态/优先级/计划),
//! todos 是模型执行的「步骤级」清单;todos.task_id 可空关联到 tasks,旧数据为 NULL,
//! 仍按会话维度工作。UI 文案固定:任务 = 目标级,清单 = 步骤级(val.md 风险表)。
//!
//! plan 只存结构化 JSON({"steps":[{id,title,status}]}),模型生成、用户可编辑,
//! 不存大段正文,避免数据库膨胀。

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

/// 任务行(与 tasks 表结构对齐)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub session_id: String,
    pub title: String,
    pub goal: String,
    /// pending / running / paused / done / failed / cancelled
    pub status: String,
    /// low / normal / high
    pub priority: String,
    /// 计划步骤 JSON;None = 未规划
    pub plan: Option<String>,
    /// Task Mode 阶段(V51):'' / planning / executing / verifying
    pub phase: String,
    /// 截止时间(RFC3339);None = 无
    pub deadline: Option<String>,
    /// 阻塞原因(V51):approval / decision / error;None = 未阻塞
    pub blocked: Option<String>,
    /// P1-3 / B10:重复规则 JSON;None/空 = 一次性任务。
    /// 结构 `{"freq":"daily|weekday|weekly|monthly|interval","interval_days":N,"last_generated":"..."}`
    pub recurrence: Option<String>,
    /// P1-3 / B10:阻塞任务 id 列表(JSON 数组字符串);None/空 = 无依赖。
    pub blocked_by: Option<String>,
    pub created: String,
    pub updated: String,
}

/// 合法任务状态。done / failed / cancelled 为终态(仅约束取值,流转不做硬限制:
/// 用户可以把误标的任务改回 running,符合「计划可编辑」原则)。
pub const TASK_STATUSES: [&str; 6] = [
    "pending",
    "running",
    "paused",
    "done",
    "failed",
    "cancelled",
];

/// 合法任务优先级。
pub const TASK_PRIORITIES: [&str; 3] = ["low", "normal", "high"];

/// Task Mode 阶段(A1):planning 只读 → executing 读写 → verifying 只读验证。
/// 空串 = 未启用阶段控制(旧任务与 Chat 模式行为不变)。
pub const TASK_PHASES: [&str; 3] = ["planning", "executing", "verifying"];

fn now() -> String {
    chrono::Local::now().to_rfc3339()
}

fn row_to_task(r: &rusqlite::Row) -> rusqlite::Result<Task> {
    Ok(Task {
        id: r.get(0)?,
        session_id: r.get(1)?,
        title: r.get(2)?,
        goal: r.get(3)?,
        status: r.get(4)?,
        priority: r.get(5)?,
        plan: r.get(6)?,
        phase: r.get(9)?,
        deadline: r.get(10)?,
        blocked: r.get(11)?,
        // P1-3:V63 新增两列,旧行兼容(None)。
        recurrence: r.get(12).unwrap_or(None),
        blocked_by: r.get(13).unwrap_or(None),
        created: r.get(7)?,
        updated: r.get(8)?,
    })
}

const COLS: &str = "id, session_id, title, goal, status, priority, plan, created, updated, phase, deadline, blocked, recurrence, blocked_by";

fn check_priority(priority: &str) -> Result<(), String> {
    if TASK_PRIORITIES.contains(&priority) {
        Ok(())
    } else {
        Err(format!(
            "invalid priority: {priority}(可选:{})",
            TASK_PRIORITIES.join("/")
        ))
    }
}

fn check_status(status: &str) -> Result<(), String> {
    if TASK_STATUSES.contains(&status) {
        Ok(())
    } else {
        Err(format!(
            "invalid status: {status}(可选:{})",
            TASK_STATUSES.join("/")
        ))
    }
}

/// 新建任务(默认 pending)。title 去空白后为空则报错。
pub fn create(
    conn: &Connection,
    session_id: &str,
    title: &str,
    goal: &str,
    priority: &str,
) -> Result<Task, String> {
    let title = title.trim();
    if title.is_empty() {
        return Err("任务标题不能为空".into());
    }
    check_priority(priority)?;
    let t = Task {
        id: uuid::Uuid::new_v4().to_string(),
        session_id: session_id.into(),
        title: title.into(),
        goal: goal.trim().into(),
        status: "pending".into(),
        priority: priority.into(),
        plan: None,
        // 新建即进入执行阶段:阶段闸门需要在「有任务行」时才生效,
        // 留空会让 planning/verifying 永远无从切换(B2)。
        phase: "executing".into(),
        deadline: None,
        blocked: None,
        // P1-3:新建任务默认无重复规则、无依赖。
        recurrence: None,
        blocked_by: None,
        created: now(),
        updated: now(),
    };
    conn.execute(
        "INSERT INTO tasks(id, session_id, title, goal, status, priority, plan, created, updated, phase)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, ?8, ?9)",
        rusqlite::params![
            t.id,
            t.session_id,
            t.title,
            t.goal,
            t.status,
            t.priority,
            t.created,
            t.updated,
            t.phase
        ],
    )
    .map_err(|e| format!("任务写入失败: {e}"))?;
    Ok(t)
}

/// 按创建时间正序列出会话任务(面板按状态分组,组内按创建序)。
pub fn list_by_session(conn: &Connection, session_id: &str) -> Result<Vec<Task>, String> {
    let mut st = conn
        .prepare(&format!(
            "SELECT {COLS} FROM tasks WHERE session_id = ?1 ORDER BY created ASC, id ASC"
        ))
        .map_err(|e| format!("任务查询失败: {e}"))?;
    let rows = st
        .query_map([session_id], row_to_task)
        .map_err(|e| format!("任务读取失败: {e}"))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("任务行解析失败: {e}"))?);
    }
    Ok(out)
}

/// 部分更新补丁:None = 不改;`Some("")` 清除 deadline / blocked / phase / recurrence / blocked_by。
#[derive(Debug, Clone, Copy, Default)]
pub struct TaskPatch<'a> {
    pub title: Option<&'a str>,
    pub goal: Option<&'a str>,
    pub status: Option<&'a str>,
    pub priority: Option<&'a str>,
    pub phase: Option<&'a str>,
    pub deadline: Option<&'a str>,
    pub blocked: Option<&'a str>,
    /// P1-3:重复规则 JSON;Some("") = 清除。
    pub recurrence: Option<&'a str>,
    /// P1-3:阻塞任务 id JSON 数组;Some("") = 清除。
    pub blocked_by: Option<&'a str>,
}

/// 部分更新:只有 patch 里非 None 的字段会被写入。阶段空串表示退出阶段控制(恢复全量工具)。
pub fn update(conn: &Connection, id: &str, patch: TaskPatch<'_>) -> Result<(), String> {
    let TaskPatch {
        title,
        goal,
        status,
        priority,
        phase,
        deadline,
        blocked,
        recurrence,
        blocked_by,
    } = patch;
    if let Some(s) = status {
        check_status(s)?;
    }
    if let Some(p) = priority {
        check_priority(p)?;
    }
    if let Some(p) = phase {
        check_phase(p)?;
    }
    if let Some(t) = title
        && t.trim().is_empty()
    {
        return Err("任务标题不能为空".into());
    }
    // P1-3:recurrence / blocked_by 写入时校验 JSON 合法性。
    if let Some(r) = recurrence
        && !r.is_empty()
    {
        serde_json::from_str::<serde_json::Value>(r)
            .map_err(|e| format!("recurrence 不是合法 JSON: {e}"))?;
    }
    if let Some(bb) = blocked_by
        && !bb.is_empty()
    {
        serde_json::from_str::<Vec<String>>(bb)
            .map_err(|e| format!("blocked_by 不是合法字符串数组 JSON: {e}"))?;
    }
    let cur: Option<Task> = conn
        .query_row(
            &format!("SELECT {COLS} FROM tasks WHERE id = ?1"),
            [id],
            row_to_task,
        )
        .ok();
    let Some(cur) = cur else {
        return Err(format!("任务不存在:{id}"));
    };
    // P1-3:被 blocked_by 引用的前置任务未完成时,不允许把任务切到 running。
    // patch 里未传 blocked_by 时,沿用当前已存的 blocked_by。
    if status == Some("running") {
        let bb_str = blocked_by
            .map(|s| s.to_string())
            .or_else(|| cur.blocked_by.clone())
            .unwrap_or_default();
        if !bb_str.trim().is_empty() {
            let ids: Vec<String> = serde_json::from_str(&bb_str).unwrap_or_default();
            for dep_id in ids {
                let dep_status: Option<String> = conn
                    .query_row(
                        "SELECT status FROM tasks WHERE id = ?1",
                        [&dep_id],
                        |r| r.get(0),
                    )
                    .ok()
                    .flatten();
                if matches!(dep_status.as_deref(), Some("pending") | Some("running") | Some("paused")) {
                    return Err(format!(
                        "任务 {id} 被 {dep_id} 阻塞,需先完成前置任务"
                    ));
                }
            }
        }
    }
    conn.execute(
        "UPDATE tasks SET title=?1, goal=?2, status=?3, priority=?4, updated=?5, \
         phase=?6, deadline=?7, blocked=?8, recurrence=?9, blocked_by=?10 WHERE id=?11",
        rusqlite::params![
            title.map(str::trim).unwrap_or(&cur.title),
            goal.map(str::trim).unwrap_or(&cur.goal),
            status.unwrap_or(&cur.status),
            priority.unwrap_or(&cur.priority),
            now(),
            phase.unwrap_or(&cur.phase),
            deadline.unwrap_or(cur.deadline.as_deref().unwrap_or("")),
            blocked.unwrap_or(cur.blocked.as_deref().unwrap_or("")),
            // P1-3:recurrence / blocked_by,None 不改,空串 = 清除。
            recurrence.map(|s| s.to_string()).or_else(|| cur.recurrence.clone()).unwrap_or_default(),
            blocked_by.map(|s| s.to_string()).or_else(|| cur.blocked_by.clone()).unwrap_or_default(),
            id
        ],
    )
    .map_err(|e| format!("任务更新失败: {e}"))?;
    Ok(())
}

/// 校验阶段:空串或 TASK_PHASES 之一。
fn check_phase(phase: &str) -> Result<(), String> {
    if phase.is_empty() || TASK_PHASES.contains(&phase) {
        Ok(())
    } else {
        Err(format!(
            "invalid phase: {phase}(可选:空 / {})",
            TASK_PHASES.join("/")
        ))
    }
}

/// 会话当前生效阶段(取最近更新且非空的任务);None = 未启用阶段控制。
pub fn active_phase(session_id: Option<&str>) -> Option<String> {
    use rusqlite::OptionalExtension;
    let sid = session_id.filter(|s| !s.trim().is_empty())?;
    if !crate::db::is_initialized() {
        return None;
    }
    let conn = crate::db::conn().lock().ok()?;
    conn.query_row(
        "SELECT phase FROM tasks WHERE session_id=?1 AND phase<>'' ORDER BY updated DESC LIMIT 1",
        [sid],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .ok()
    .flatten()
}

/// 写回计划(JSON 结构化步骤)。None 清除;Some 必须是合法 JSON,防止把大段正文写进库。
pub fn set_plan(conn: &Connection, id: &str, plan: Option<&str>) -> Result<(), String> {
    if let Some(p) = plan {
        serde_json::from_str::<serde_json::Value>(p)
            .map_err(|e| format!("plan 必须是合法 JSON: {e}"))?;
    }
    let n = conn
        .execute(
            "UPDATE tasks SET plan=?1, updated=?2 WHERE id=?3",
            rusqlite::params![plan, now(), id],
        )
        .map_err(|e| format!("计划写回失败: {e}"))?;
    if n == 0 {
        return Err(format!("任务不存在:{id}"));
    }
    Ok(())
}

/// 删除任务。todos.task_id 的关联不清空(步骤清单仍按会话维度可用)。
pub fn remove(conn: &Connection, id: &str) -> Result<(), String> {
    conn.execute("DELETE FROM tasks WHERE id=?1", [id])
        .map_err(|e| format!("任务删除失败: {e}"))?;
    Ok(())
}

/// 提升:把会话里指定的 todo 组封装成一个目标级任务,并回写 todos.task_id(B3)。
///
/// - `todo_ids` 必须都在该会话下,且原本未关联其他任务(避免破坏既有结构);
/// - 标题由调用方给,goal 为拼接的 todo 内容摘要;
/// - 已关联其他任务的 todo 会被跳过,并在返回值里报告跳过数。
///
/// 返回 (新任务, 实际提升条数, 跳过条数)。
pub fn promote_todos(
    conn: &Connection,
    session_id: &str,
    title: &str,
    todo_ids: &[String],
) -> Result<(Task, usize, usize), String> {
    let title = title.trim();
    if title.is_empty() {
        return Err("任务标题不能为空".into());
    }
    if todo_ids.is_empty() {
        return Err("请先选择要提升的清单条目".into());
    }
    // 检查 todo 是否都属于该会话
    let mut stmt = conn
        .prepare("SELECT item_id, task_id FROM todos WHERE session_id=?1 AND item_id=?2")
        .map_err(|e| format!("todo 查询失败: {e}"))?;
    let mut valid: Vec<String> = Vec::new();
    let mut skipped = 0usize;
    for id in todo_ids {
        let found: Vec<(String, Option<String>)> = stmt
            .query_map([session_id, id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
            })
            .map_err(|e| format!("todo 行解析失败: {e}"))?
            .filter_map(|r| r.ok())
            .collect();
        match found.into_iter().next() {
            Some((_, Some(existing))) if !existing.is_empty() => {
                skipped += 1;
            }
            Some((iid, None)) => valid.push(iid),
            _ => skipped += 1,
        }
    }
    drop(stmt);
    if valid.is_empty() {
        return Err("所选条目都已关联其他任务或不属于本对话".into());
    }
    let task = create(conn, session_id, title, "", "normal")?;
    // 回写 todos.task_id
    for iid in &valid {
        conn.execute(
            "UPDATE todos SET task_id=?1 WHERE session_id=?2 AND item_id=?3",
            rusqlite::params![task.id, session_id, iid],
        )
        .map_err(|e| format!("todo 关联回写失败: {e}"))?;
    }
    Ok((task, valid.len(), skipped))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::schema;

    fn mem() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        schema::migrate(&c).unwrap();
        c
    }

    #[test]
    fn create_and_list_roundtrip() {
        let conn = mem();
        let t = create(&conn, "s1", "  整理报表  ", "月度数据", "high").unwrap();
        assert_eq!(t.title, "整理报表");
        assert_eq!(t.status, "pending");
        let list = list_by_session(&conn, "s1").unwrap();
        assert_eq!(list.len(), 1);
        assert!(list_by_session(&conn, "s2").unwrap().is_empty());
    }

    #[test]
    fn update_validates_enums_and_title() {
        let conn = mem();
        let t = create(&conn, "s1", "a", "", "normal").unwrap();
        let patch = |status: Option<&'static str>| TaskPatch {
            status,
            ..Default::default()
        };
        assert!(update(&conn, &t.id, patch(Some("running"))).is_ok());
        assert!(update(&conn, &t.id, patch(Some("bogus"))).is_err());
        assert!(
            update(
                &conn,
                &t.id,
                TaskPatch {
                    priority: Some("urgent"),
                    ..Default::default()
                }
            )
            .is_err()
        );
        assert!(
            update(
                &conn,
                &t.id,
                TaskPatch {
                    title: Some("  "),
                    ..Default::default()
                }
            )
            .is_err()
        );
        assert!(update(&conn, "missing", patch(Some("done"))).is_err());
        let cur = list_by_session(&conn, "s1").unwrap().pop().unwrap();
        assert_eq!(cur.status, "running");
    }

    /// A1:阶段可写可清空,且非法阶段被拒。
    #[test]
    fn phase_roundtrip_and_validation() {
        let conn = mem();
        let t = create(&conn, "s1", "改登录", "", "high").unwrap();
        let phase = |p: &'static str| TaskPatch {
            phase: Some(p),
            ..Default::default()
        };
        assert!(update(&conn, &t.id, phase("planning")).is_ok());
        assert_eq!(
            list_by_session(&conn, "s1").unwrap().pop().unwrap().phase,
            "planning"
        );
        assert!(update(&conn, &t.id, phase("bogus")).is_err());
        update(&conn, &t.id, phase("")).unwrap();
        assert_eq!(
            list_by_session(&conn, "s1").unwrap().pop().unwrap().phase,
            ""
        );
    }

    #[test]
    fn set_plan_requires_valid_json() {
        let conn = mem();
        let t = create(&conn, "s1", "a", "", "low").unwrap();
        assert!(set_plan(&conn, &t.id, Some("not json")).is_err());
        set_plan(
            &conn,
            &t.id,
            Some(r#"{"steps":[{"id":"1","title":"查数","status":"pending"}]}"#),
        )
        .unwrap();
        let cur = list_by_session(&conn, "s1").unwrap().pop().unwrap();
        assert!(cur.plan.unwrap().contains("查数"));
        set_plan(&conn, &t.id, None).unwrap();
        assert!(set_plan(&conn, "missing", Some("{}")).is_err());
    }

    #[test]
    fn remove_keeps_other_sessions() {
        let conn = mem();
        let a = create(&conn, "s1", "a", "", "normal").unwrap();
        create(&conn, "s2", "b", "", "normal").unwrap();
        remove(&conn, &a.id).unwrap();
        assert!(list_by_session(&conn, "s1").unwrap().is_empty());
        assert_eq!(list_by_session(&conn, "s2").unwrap().len(), 1);
    }

    #[test]
    fn promote_todos_links_selected_and_skips_linked() {
        let conn = mem();
        use crate::db::todos::{replace, TodoItem};
        let item = |id: &str| TodoItem {
            id: id.into(),
            content: format!("步骤 {id}"),
            status: "pending".into(),
            priority: "medium".into(),
            task_id: None,
            subagent_id: None,
        };
        replace(
            &conn,
            "s1",
            &[item("a"), item("b"), item("c")],
        )
        .unwrap();
        let (t, lifted, skipped) = promote_todos(
            &conn,
            "s1",
            "完成本周实验",
            &["a".into(), "b".into(), "ghost".into()],
        )
        .unwrap();
        assert_eq!(t.session_id, "s1");
        assert_eq!(lifted, 2);
        assert_eq!(skipped, 1); // ghost 不存在
        let list = crate::db::todos::list(&conn, "s1").unwrap();
        assert_eq!(list[0].task_id.as_deref(), Some(t.id.as_str()));
        assert_eq!(list[1].task_id.as_deref(), Some(t.id.as_str()));
        assert!(list[2].task_id.is_none());

        // 已经关联到 t 的 a 再次提升会被拒绝(全部已关联 = 无可提升项)
        let err = promote_todos(&conn, "s1", "重复提升", &["a".into()]);
        assert!(err.is_err());
    }

    #[test]
    fn promote_todos_rejects_empty_title_or_ids() {
        let conn = mem();
        assert!(promote_todos(&conn, "s1", "  ", &[]).is_err());
        assert!(promote_todos(&conn, "s1", "标题", &[]).is_err());
    }

    // P1-3 / B10:重复任务与依赖。
    #[test]
    fn update_rejects_running_when_blocked_by_unfinished_dep() {
        let conn = mem();
        let dep = create(&conn, "s1", "前置", "目标", "normal").unwrap();
        let cur = create(&conn, "s1", "后继", "目标", "normal").unwrap();
        // 给 cur 加 blocked_by = [dep.id]
        update(
            &conn,
            &cur.id,
            TaskPatch {
                title: None,
                goal: None,
                status: None,
                priority: None,
                phase: None,
                deadline: None,
                blocked: None,
                recurrence: None,
                blocked_by: Some(&format!("[\"{}\"]", dep.id)),
            },
        )
        .unwrap();
        // dep 仍 pending → cur 切 running 必须被拒
        let err = update(
            &conn,
            &cur.id,
            TaskPatch {
                title: None,
                goal: None,
                status: Some("running"),
                priority: None,
                phase: None,
                deadline: None,
                blocked: None,
                recurrence: None,
                blocked_by: None,
            },
        )
        .unwrap_err();
        assert!(err.contains("阻塞"));

        // dep 置 done 后,cur 切 running 放行
        update(
            &conn,
            &dep.id,
            TaskPatch {
                title: None,
                goal: None,
                status: Some("done"),
                priority: None,
                phase: None,
                deadline: None,
                blocked: None,
                recurrence: None,
                blocked_by: None,
            },
        )
        .unwrap();
        update(
            &conn,
            &cur.id,
            TaskPatch {
                title: None,
                goal: None,
                status: Some("running"),
                priority: None,
                phase: None,
                deadline: None,
                blocked: None,
                recurrence: None,
                blocked_by: None,
            },
        )
        .unwrap();
    }

    #[test]
    fn update_rejects_invalid_recurrence_json() {
        let conn = mem();
        let t = create(&conn, "s1", "x", "y", "normal").unwrap();
        let err = update(
            &conn,
            &t.id,
            TaskPatch {
                title: None,
                goal: None,
                status: None,
                priority: None,
                phase: None,
                deadline: None,
                blocked: None,
                recurrence: Some("not-json{"),
                blocked_by: None,
            },
        )
        .unwrap_err();
        assert!(err.contains("recurrence"));
    }
}
