//! N2:会话文件检查点命令(创建 / 列表 / 恢复 / 从这里重来 / 删除)。

use crate::checkpoints::{self, Checkpoint, RestoreReport};

/// 创建检查点:只快照本轮被写工具改过的文件;没有写入时返回 null。
#[tauri::command]
pub async fn checkpoint_create(
    session_id: String,
    branch_id: Option<String>,
    message_id: Option<String>,
    label: Option<String>,
) -> Result<Option<Checkpoint>, String> {
    checkpoints::create(
        &session_id,
        branch_id.as_deref().unwrap_or("main"),
        message_id.as_deref(),
        label.as_deref().unwrap_or(""),
    )
}

/// 会话检查点列表(新 → 旧)。
#[tauri::command]
pub async fn checkpoint_list(
    session_id: String,
    branch_id: Option<String>,
) -> Result<Vec<Checkpoint>, String> {
    checkpoints::list(&session_id, branch_id.as_deref())
}

/// 恢复到指定检查点;有外部修改时中止并返回冲突文件。
#[tauri::command]
pub async fn checkpoint_restore(id: String) -> Result<RestoreReport, String> {
    checkpoints::restore(&id)
}

/// 恢复到某条消息之前最近的检查点(消息右键「从这里重来」)。
#[tauri::command]
pub async fn checkpoint_restore_to_message(
    session_id: String,
    branch_id: Option<String>,
    message_id: i64,
) -> Result<Option<RestoreReport>, String> {
    checkpoints::restore_to_message(&session_id, branch_id.as_deref(), message_id)
}

/// 删除检查点(含磁盘快照)。
#[tauri::command]
pub async fn checkpoint_delete(id: String) -> Result<(), String> {
    checkpoints::delete(&id)
}
