//! 会话级设置命令(从 crud.rs 拆出)。

use crate::db::sessions;

/// 更新会话级设置(系统提示词 / 上下文滑窗)。system_prompt 空字符串 = 清除。
#[tauri::command]
pub async fn update_session_settings(
    id: String,
    system_prompt: Option<String>,
    max_context_messages: i64,
) -> Result<(), String> {
    sessions::update_settings(&id, system_prompt.as_deref(), max_context_messages)
}

/// 更新会话的对话内联网开关(V5)。
#[tauri::command]
pub async fn set_session_web_search(id: String, enabled: bool) -> Result<(), String> {
    sessions::set_web_search(&id, enabled)
}

/// 更新切换模型时的记忆注入策略(V6,迭代 D3.1):full / summary / hybrid / none。
#[tauri::command]
pub async fn set_session_memory_strategy(id: String, strategy: String) -> Result<(), String> {
    sessions::set_memory_strategy(&id, &strategy)
}

/// 更新会话级工作台模式覆盖(V24 / D16):inherit / chat / work。
#[tauri::command]
pub async fn set_session_workbench_mode(id: String, mode: String) -> Result<(), String> {
    sessions::set_workbench_mode(&id, &mode)
}

/// 更新会话运行模式(V50):chat = 不接触本机;task = 全量能力。
#[tauri::command]
pub async fn set_session_mode(id: String, mode: String) -> Result<(), String> {
    sessions::set_mode(&id, &mode)
}

/// 置顶/取消置顶(V64 / P1-5)。置顶后会话在侧栏排最顶,重启仍保持。
#[tauri::command]
pub async fn set_session_pinned(id: String, pinned: bool) -> Result<(), String> {
    sessions::set_pinned(&id, pinned)
}

/// 更新会话标签(V64 / P1-5)。tags 为逗号分隔原始字符串;后端统一 trim 去空。
#[tauri::command]
pub async fn set_session_tags(id: String, tags: String) -> Result<(), String> {
    sessions::set_tags(&id, &tags)
}
