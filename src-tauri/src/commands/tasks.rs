//! 任务命令(V25 / D8):参数校验与转发,业务落 `tasks` 领域模块。
//!
//! 创建/更新/改计划/删除成功后广播一次 `island://update`,
//! 让状态岛的「运行中 / 待办」计数即时刷新。

use tauri::AppHandle;

use crate::db;
use crate::tasks::{self, Task};

/// 新建目标级任务(工作台任务计划面板)。
#[tauri::command]
pub async fn task_create(
    app: AppHandle,
    session_id: String,
    title: String,
    goal: Option<String>,
    priority: Option<String>,
) -> Result<Task, String> {
    let conn = db::conn()
        .lock()
        .map_err(|e| format!("db lock 失败: {e}"))?;
    let task = tasks::create(
        &conn,
        &session_id,
        &title,
        goal.as_deref().unwrap_or(""),
        priority.as_deref().unwrap_or("normal"),
    )?;
    drop(conn);
    super::island::emit_update(&app);
    Ok(task)
}

/// 列出会话全部任务(按创建序;前端按状态分组)。
#[tauri::command]
pub async fn task_list(session_id: String) -> Result<Vec<Task>, String> {
    let conn = db::conn()
        .lock()
        .map_err(|e| format!("db lock 失败: {e}"))?;
    tasks::list_by_session(&conn, &session_id)
}

/// 任务更新补丁(None / 缺省 = 不改;空串清除 deadline / blocked / phase)。
#[derive(serde::Deserialize)]
pub struct TaskPatchInput {
    pub title: Option<String>,
    pub goal: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub phase: Option<String>,
    pub deadline: Option<String>,
    pub blocked: Option<String>,
    /// P1-3:重复规则 JSON;None 不改,Some("") = 清除。
    pub recurrence: Option<String>,
    /// P1-3:阻塞任务 id JSON 数组;None 不改,Some("") = 清除。
    pub blocked_by: Option<String>,
}

/// 部分更新任务字段(只写 patch 中出现的字段)。
#[tauri::command]
pub async fn task_update(app: AppHandle, id: String, patch: TaskPatchInput) -> Result<(), String> {
    let conn = db::conn()
        .lock()
        .map_err(|e| format!("db lock 失败: {e}"))?;
    tasks::update(
        &conn,
        &id,
        tasks::TaskPatch {
            title: patch.title.as_deref(),
            goal: patch.goal.as_deref(),
            status: patch.status.as_deref(),
            priority: patch.priority.as_deref(),
            phase: patch.phase.as_deref(),
            deadline: patch.deadline.as_deref(),
            blocked: patch.blocked.as_deref(),
            // P1-3:recurrence / blocked_by 由 patch 字段透传,缺省不改。
            recurrence: patch.recurrence.as_deref(),
            blocked_by: patch.blocked_by.as_deref(),
        },
    )?;
    drop(conn);
    super::island::emit_update(&app);
    Ok(())
}

/// 写回任务计划(plan JSON);null 清除。
#[tauri::command]
pub async fn task_set_plan(app: AppHandle, id: String, plan: Option<String>) -> Result<(), String> {
    let conn = db::conn()
        .lock()
        .map_err(|e| format!("db lock 失败: {e}"))?;
    tasks::set_plan(&conn, &id, plan.as_deref())?;
    drop(conn);
    super::island::emit_update(&app);
    Ok(())
}

/// 删除任务。
#[tauri::command]
pub async fn task_delete(app: AppHandle, id: String) -> Result<(), String> {
    let conn = db::conn()
        .lock()
        .map_err(|e| format!("db lock 失败: {e}"))?;
    tasks::remove(&conn, &id)?;
    drop(conn);
    super::island::emit_update(&app);
    Ok(())
}

/// 提升 todo 组为目标级任务(B3):选中若干步骤清单条目,封装成一个任务并回写 task_id。
#[derive(serde::Deserialize)]
pub struct TaskPromoteIn {
    pub session_id: String,
    pub title: String,
    pub todo_ids: Vec<String>,
}

#[tauri::command]
pub async fn task_promote_todos(
    app: AppHandle,
    input: TaskPromoteIn,
) -> Result<Task, String> {
    let items: Vec<crate::db::todos::TodoItem>;
    let task: Task;
    {
        let conn = db::conn()
            .lock()
            .map_err(|e| format!("db lock 失败: {e}"))?;
        let (t, _lifted, _skipped) = tasks::promote_todos(
            &conn,
            &input.session_id,
            &input.title,
            &input.todo_ids,
        )?;
        task = t;
        items = crate::db::todos::list(&conn, &input.session_id).unwrap_or_default();
    }
    // 提升即任务建成,状态岛计数即时刷新
    super::island::emit_update(&app);
    // 同时把 todos 快照推给对话页,避免用户看不到「已关联」的视觉反馈
    crate::diagnostics::safe_emit(&app, &format!("session-todos-{}", input.session_id), &items);
    Ok(task)
}
