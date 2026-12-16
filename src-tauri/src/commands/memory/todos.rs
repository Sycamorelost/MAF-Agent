//! 界面追加待办(C4 验证失败回灌 / R1 场景模板)。
//!
//! 与模型侧 `todo_write` 的整表覆盖不同:这里只追加,按内容幂等去重,
//! 不改动模型已维护的条目状态,完成后推送 `session-todos-{id}` 让面板刷新。

use serde::Deserialize;

/// 追加待办的入参。
#[derive(Debug, Deserialize)]
pub struct AppendTodoIn {
    pub content: String,
    pub priority: Option<String>,
    pub task_id: Option<String>,
}

/// 追加待办:合并现有清单后整表替换并推送事件。
#[tauri::command]
pub async fn todo_append(
    session_id: String,
    items: Vec<AppendTodoIn>,
    app: tauri::AppHandle,
) -> Result<Vec<crate::db::todos::TodoItem>, String> {
    let mut list = crate::db::todos::list_async(&session_id).await?;
    let stamp = chrono::Utc::now().timestamp_millis();
    for (i, it) in items.into_iter().take(20).enumerate() {
        let content: String = it.content.trim().chars().take(500).collect();
        if content.is_empty() || list.iter().any(|x| x.content == content) {
            continue;
        }
        let priority = it
            .priority
            .filter(|p| matches!(p.as_str(), "high" | "medium" | "low"))
            .unwrap_or_else(|| "medium".into());
        list.push(crate::db::todos::TodoItem {
            id: format!("ui-{stamp}-{i}"),
            content,
            status: "pending".into(),
            priority,
            task_id: it
                .task_id
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            subagent_id: None,
        });
    }
    {
        let conn = crate::db::conn()
            .lock()
            .map_err(|e| format!("db lock 失败: {e}"))?;
        crate::db::todos::replace(&conn, &session_id, &list)?;
    }
    crate::diagnostics::safe_emit(&app, &format!("session-todos-{session_id}"), &list);
    Ok(list)
}
