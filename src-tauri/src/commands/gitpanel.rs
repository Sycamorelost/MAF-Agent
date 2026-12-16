//! W4 D-03 本地 Git 面板 IPC:状态 / 差异 / 历史 / 暂存 / 提交 / 分支 / stash / blame / 冲突。
//!
//! 全部以会话绑定工作区为仓库目录;未安装 Git 或非仓库时返回可降级状态,不抛异常。

use std::path::PathBuf;

use crate::git::{self, BlameLine, CommitEntry, ConflictBlock, FileDiff, RepoStatus, StashEntry};

fn workspace(session_id: &str) -> Result<PathBuf, String> {
    crate::fs::paths::resolve_workspace_root(Some(session_id))
}

fn status_or_unavailable(session_id: &str) -> RepoStatus {
    match workspace(session_id) {
        Ok(root) => git::repo_status(&root),
        Err(e) => RepoStatus::unavailable("", format!("工作区不可用: {e}")),
    }
}

#[tauri::command]
pub fn git_status(session_id: String) -> RepoStatus {
    status_or_unavailable(&session_id)
}

#[tauri::command]
pub fn git_diff(session_id: String, path: String, staged: bool) -> Result<FileDiff, String> {
    git::file_diff(&workspace(&session_id)?, &path, staged).map_err(|e| e.message())
}

#[tauri::command]
pub fn git_log(session_id: String, limit: Option<u32>) -> Result<Vec<CommitEntry>, String> {
    git::log(&workspace(&session_id)?, limit.unwrap_or(30))
}

#[tauri::command]
pub fn git_stage(session_id: String, paths: Vec<String>) -> Result<(), String> {
    git::stage(&workspace(&session_id)?, &paths)
}

#[tauri::command]
pub fn git_unstage(session_id: String, paths: Vec<String>) -> Result<(), String> {
    git::unstage(&workspace(&session_id)?, &paths)
}

#[tauri::command]
pub fn git_commit(session_id: String, message: String) -> Result<CommitEntry, String> {
    git::commit(&workspace(&session_id)?, &message)
}

#[tauri::command]
pub fn git_branch_create(session_id: String, name: String, checkout: bool) -> Result<(), String> {
    git::branch_create(&workspace(&session_id)?, &name, checkout)
}

#[tauri::command]
pub fn git_checkout(session_id: String, name: String) -> Result<(), String> {
    git::checkout(&workspace(&session_id)?, &name)
}

/// 依据暂存区生成提交信息(纯本地规则)。
#[tauri::command]
pub fn git_commit_message_suggest(session_id: String) -> String {
    git::suggest_commit_message(&status_or_unavailable(&session_id))
}

#[tauri::command]
pub fn git_stash_list(session_id: String) -> Result<Vec<StashEntry>, String> {
    git::stash_list(&workspace(&session_id)?)
}

#[tauri::command]
pub fn git_stash_restore(session_id: String, index: u32, drop: bool) -> Result<(), String> {
    git::stash_restore(&workspace(&session_id)?, index, drop)
}

#[tauri::command]
pub fn git_blame(
    session_id: String,
    path: String,
    max_lines: Option<u32>,
) -> Result<Vec<BlameLine>, String> {
    git::blame(&workspace(&session_id)?, &path, max_lines.unwrap_or(200))
}

#[tauri::command]
pub fn git_conflicts(session_id: String, path: String) -> Result<Vec<ConflictBlock>, String> {
    git::conflicts(&workspace(&session_id)?, &path)
}
