//! 目标级任务工具:task_create / task_update / task_list。
//!
//! 与 `todo_*` 的分工:todo 是模型执行的步骤级清单,task 是用户可见的目标级卡片
//! (标题/目标/状态/阶段/截止时间)。三者都只写会话内状态,不触碰磁盘与网络,
//! 因此与 `todo_write` 同属只读工具面:免审批、计划模式可用。

use serde_json::Value;

use crate::tasks::{self, TaskPatch};

/// 本模块负责的工具名。
pub(super) fn handles(name: &str) -> bool {
    matches!(name, "task_create" | "task_update" | "task_list")
}

pub(super) fn exec(name: &str, args: &Value, session_id: Option<&str>) -> (String, bool) {
    match name {
        "task_create" => create_exec(args, session_id),
        "task_update" => update_exec(args, session_id),
        "task_list" => list_exec(session_id),
        _ => ("未知内置工具".into(), false),
    }
}

/// 取非空字符串参数(用于必填项)。
fn text_arg<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// 取原始字符串参数:空串保留(表示显式清除),缺省为 None(不改)。
fn patch_arg<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(|v| v.as_str()).map(str::trim)
}

fn create_exec(args: &Value, session_id: Option<&str>) -> (String, bool) {
    let Some(sid) = session_id else {
        return ("任务需要会话上下文,当前不可用".into(), false);
    };
    let Some(title) = text_arg(args, "title") else {
        return ("缺少 title 参数:请给出可执行的任务标题".into(), false);
    };
    let goal = text_arg(args, "goal").unwrap_or("");
    let priority = text_arg(args, "priority").unwrap_or("normal");
    let conn = match crate::db::conn().lock() {
        Ok(c) => c,
        Err(e) => return (format!("db lock 失败: {e}"), false),
    };
    match tasks::create(&conn, sid, title, goal, priority) {
        Ok(t) => (
            format!(
                "已创建任务「{}」(id={},状态={},阶段={},优先级={})。\
                 后续用 task_update 推进状态与阶段;步骤清单仍用 todo_write,可用 task_id={} 关联。",
                t.title, t.id, t.status, t.phase, t.priority, t.id
            ),
            true,
        ),
        Err(e) => (format!("任务创建失败:{e}"), false),
    }
}

fn update_exec(args: &Value, session_id: Option<&str>) -> (String, bool) {
    let Some(sid) = session_id else {
        return ("任务需要会话上下文,当前不可用".into(), false);
    };
    let Some(id) = text_arg(args, "id") else {
        return ("缺少 id 参数".into(), false);
    };
    let conn = match crate::db::conn().lock() {
        Ok(c) => c,
        Err(e) => return (format!("db lock 失败: {e}"), false),
    };
    // 只允许改本会话的任务,避免跨会话误写。
    let owned = tasks::list_by_session(&conn, sid)
        .map(|list| list.into_iter().any(|t| t.id == id))
        .unwrap_or(false);
    if !owned {
        return ("任务不属于当前会话或不存在".into(), false);
    }
    let patch = TaskPatch {
        title: patch_arg(args, "title"),
        goal: patch_arg(args, "goal"),
        status: patch_arg(args, "status"),
        priority: patch_arg(args, "priority"),
        phase: patch_arg(args, "phase"),
        deadline: patch_arg(args, "deadline"),
        blocked: patch_arg(args, "blocked"),
        // P1-3:模型工具默认不传重复规则/依赖,保持 None 不改。
        recurrence: None,
        blocked_by: None,
    };
    match tasks::update(&conn, id, patch) {
        Ok(()) => (
            format!("任务 {id} 已更新。若已全部完成,请把 status 置为 done。"),
            true,
        ),
        Err(e) => (format!("任务更新失败:{e}"), false),
    }
}

fn list_exec(session_id: Option<&str>) -> (String, bool) {
    let Some(sid) = session_id else {
        return ("任务需要会话上下文,当前不可用".into(), false);
    };
    let conn = match crate::db::conn().lock() {
        Ok(c) => c,
        Err(e) => return (format!("db lock 失败: {e}"), false),
    };
    let list = match tasks::list_by_session(&conn, sid) {
        Ok(v) => v,
        Err(e) => return (format!("任务读取失败:{e}"), false),
    };
    if list.is_empty() {
        return ("本会话还没有目标级任务;需要时用 task_create 建立。".into(), true);
    }
    let mut out = format!("本会话目标级任务共 {} 条:\n", list.len());
    for t in list.iter().take(50) {
        out.push_str(&format!(
            "\n- [{}] {} (id={}",
            t.status, t.title, t.id
        ));
        if !t.phase.is_empty() {
            out.push_str(&format!(", 阶段={}", t.phase));
        }
        if let Some(d) = &t.deadline {
            out.push_str(&format!(", 截止={d}"));
        }
        if let Some(b) = &t.blocked {
            out.push_str(&format!(", 阻塞={b}"));
        }
        out.push_str(")\n");
        if let Some(plan) = &t.plan {
            if let Ok(v) = serde_json::from_str::<Value>(plan) {
                if let Some(steps) = v.get("steps").and_then(|s| s.as_array()) {
                    let done = steps
                        .iter()
                        .filter(|s| s.get("status").and_then(|x| x.as_str()) == Some("completed"))
                        .count();
                    out.push_str(&format!("  步骤 {}/{}\n", done, steps.len()));
                }
            }
        }
    }
    (out, true)
}
