//! D-04:逐文件 / 逐 hunk 审阅与回滚命令。

use crate::hunks::{self, ApplyReport, ReviewDiff, UndoEntry, UndoReport};

/// 生成「检查点快照 ↔ 当前文件」的 hunk;超限 / 二进制降级为提示。
#[tauri::command]
pub fn hunk_review(checkpoint_id: String, path: String) -> Result<ReviewDiff, String> {
    hunks::review(&checkpoint_id, &path)
}

/// 应用:拒绝的变更块还原为快照内容,其余保留当前;写文件前备份并记日志。
#[tauri::command]
pub fn hunk_apply(
    checkpoint_id: String,
    path: String,
    reject: Vec<String>,
) -> Result<ApplyReport, String> {
    hunks::apply(&checkpoint_id, &path, &reject)
}

/// 撤销一次应用(幂等)。
#[tauri::command]
pub fn hunk_undo(log_id: String) -> Result<UndoReport, String> {
    hunks::undo(&log_id)
}

/// 逐 hunk 操作日志(新 → 旧)。
#[tauri::command]
pub fn hunk_log(session_id: Option<String>) -> Vec<UndoEntry> {
    hunks::log_list(session_id.as_deref())
}
