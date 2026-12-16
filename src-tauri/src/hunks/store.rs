//! D-04 撤销日志:应用前把「当前文件」备份到 `data/hunk-review/undo/`,
//! 撤销 = 写回备份并标记已撤销;重复撤销是幂等空操作(备份保留)。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// 日志最多保留的条数(超出丢弃最旧的记录与备份)。
const MAX_ENTRIES: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndoEntry {
    pub id: String,
    pub checkpoint_id: String,
    pub session_id: String,
    /// 工作区相对路径
    pub path: String,
    pub created: String,
    pub undone: bool,
    /// 备份字节数
    pub bytes: usize,
}

fn base() -> PathBuf {
    crate::paths::data_dir().join("hunk-review")
}

fn log_path(base: &Path) -> PathBuf {
    base.join("log.json")
}

fn backup_path(base: &Path, id: &str) -> PathBuf {
    base.join("undo").join(format!("{id}.bak"))
}

pub(crate) fn read_all_at(base: &Path) -> Vec<UndoEntry> {
    std::fs::read_to_string(log_path(base))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn write_all_at(base: &Path, entries: &[UndoEntry]) -> Result<(), String> {
    std::fs::create_dir_all(base).map_err(|e| format!("创建撤销日志目录失败: {e}"))?;
    let text = serde_json::to_string_pretty(entries).map_err(|e| e.to_string())?;
    std::fs::write(log_path(base), text).map_err(|e| format!("写入撤销日志失败: {e}"))
}

pub fn list(session_id: Option<&str>) -> Vec<UndoEntry> {
    read_all_at(&base())
        .into_iter()
        .filter(|e| session_id.is_none_or(|s| e.session_id == s))
        .collect()
}

/// 写入备份 + 追加日志,返回新记录。
pub(crate) fn begin_at(
    base: &Path,
    checkpoint_id: &str,
    session_id: &str,
    path: &str,
    pre: &[u8],
) -> Result<UndoEntry, String> {
    let id = uuid::Uuid::new_v4().to_string();
    let dir = base.join("undo");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建备份目录失败: {e}"))?;
    std::fs::write(backup_path(base, &id), pre).map_err(|e| format!("写入撤销备份失败: {e}"))?;
    let entry = UndoEntry {
        id,
        checkpoint_id: checkpoint_id.to_string(),
        session_id: session_id.to_string(),
        path: path.to_string(),
        created: chrono::Local::now().to_rfc3339(),
        undone: false,
        bytes: pre.len(),
    };
    let mut entries = read_all_at(base);
    entries.push(entry.clone());
    prune_at(base, &mut entries);
    write_all_at(base, &entries)?;
    Ok(entry)
}

pub fn begin(
    checkpoint_id: &str,
    session_id: &str,
    path: &str,
    pre: &[u8],
) -> Result<UndoEntry, String> {
    begin_at(&base(), checkpoint_id, session_id, path, pre)
}

fn prune_at(base: &Path, entries: &mut Vec<UndoEntry>) {
    if entries.len() <= MAX_ENTRIES {
        return;
    }
    let removed: Vec<UndoEntry> = entries.drain(..entries.len() - MAX_ENTRIES).collect();
    for e in removed {
        let _ = std::fs::remove_file(backup_path(base, &e.id));
    }
}

pub(crate) fn get_at(base: &Path, id: &str) -> Option<UndoEntry> {
    read_all_at(base).into_iter().find(|e| e.id == id)
}

pub fn get(id: &str) -> Option<UndoEntry> {
    get_at(&base(), id)
}

pub(crate) fn read_backup_at(base: &Path, id: &str) -> Result<Vec<u8>, String> {
    std::fs::read(backup_path(base, id)).map_err(|e| format!("撤销备份缺失: {e}"))
}

pub fn read_backup(id: &str) -> Result<Vec<u8>, String> {
    read_backup_at(&base(), id)
}

pub(crate) fn mark_undone_at(base: &Path, id: &str) -> Result<(), String> {
    let mut entries = read_all_at(base);
    if let Some(e) = entries.iter_mut().find(|e| e.id == id) {
        e.undone = true;
    }
    write_all_at(base, &entries)
}

pub fn mark_undone(id: &str) -> Result<(), String> {
    mark_undone_at(&base(), id)
}
