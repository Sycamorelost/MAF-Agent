//! D-04:逐文件 / 逐 hunk 审阅与回滚。
//!
//! 差异来源是「最近检查点快照 ↔ 工作区当前文件」,不是 Git 索引:
//! - `review`:生成带上下文的 hunk(行号 + 类型 + 文本);
//! - `apply`:按拒绝的变更块写回文件,其余保留当前内容;应用前先备份并记日志;
//! - `undo`:写回备份,可重复调用(幂等)。
//!
//! 限制:单文件 200KB / 2000 行;二进制与超限文件降级为可读提示,不做行级操作。

pub mod store;
pub mod textdiff;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

pub use store::UndoEntry;

/// 审阅结果里的一行。
#[derive(Debug, Clone, Serialize)]
pub struct ReviewLine {
    /// ' ' 上下文 / '-' 快照侧 / '+' 当前侧
    pub kind: String,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
    pub text: String,
}

/// 一个可整体接受 / 拒绝的 hunk。
#[derive(Debug, Clone, Serialize)]
pub struct ReviewHunk {
    pub id: String,
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    /// 该 hunk 覆盖的变更块标识(`c0`…),拒绝时原样回传
    pub block_ids: Vec<String>,
    pub lines: Vec<ReviewLine>,
}

/// 单文件审阅结果。
#[derive(Debug, Clone, Serialize)]
pub struct ReviewDiff {
    pub path: String,
    /// true = 文件过大 / 二进制,只能整文件恢复
    pub truncated: bool,
    pub additions: u32,
    pub deletions: u32,
    pub note: Option<String>,
    pub hunks: Vec<ReviewHunk>,
}

/// 应用结果。
#[derive(Debug, Clone, Serialize)]
pub struct ApplyReport {
    pub path: String,
    pub written: bool,
    pub accepted: usize,
    pub rejected: usize,
    pub log_id: Option<String>,
    pub note: Option<String>,
}

/// 撤销结果。
#[derive(Debug, Clone, Serialize)]
pub struct UndoReport {
    pub path: String,
    pub restored: bool,
    /// true = 之前已撤销过,本次未写文件
    pub already: bool,
    pub note: Option<String>,
}

struct Loaded {
    target: PathBuf,
    old: String,
    current: String,
}

fn snapshot_path(checkpoint_id: &str, rel: &str) -> PathBuf {
    crate::paths::data_dir()
        .join("checkpoints")
        .join(checkpoint_id)
        .join("files")
        .join(rel)
}

fn load_checkpoint(id: &str) -> Result<crate::checkpoints::Checkpoint, String> {
    let conn = crate::db::conn()
        .lock()
        .map_err(|e| format!("db lock 失败: {e}"))?;
    crate::checkpoints::get_with(&conn, id).ok_or_else(|| "检查点不存在".to_string())
}

fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(4096).any(|b| *b == 0)
}

fn load(cp: &crate::checkpoints::Checkpoint, rel: &str) -> Result<Loaded, String> {
    if !cp.complete {
        return Err("该检查点超过 50MB,仅保存清单,无法逐 hunk 回滚".into());
    }
    if !cp.files.iter().any(|f| f.rel == rel) {
        return Err("该文件不在检查点范围内".into());
    }
    let root = crate::fs::paths::resolve_workspace_root(Some(&cp.session_id))
        .map_err(|e| format!("工作区不可用: {e}"))?;
    let target = crate::fs::paths::ensure_within(&root, Path::new(rel))?;
    let old_bytes = std::fs::read(snapshot_path(&cp.id, rel))
        .map_err(|e| format!("读取检查点快照失败: {e}"))?;
    let cur_bytes = std::fs::read(&target).map_err(|e| format!("读取当前文件失败: {e}"))?;
    if is_binary(&old_bytes) || is_binary(&cur_bytes) {
        return Err("二进制文件不支持逐行审阅".into());
    }
    Ok(Loaded {
        target,
        old: String::from_utf8(old_bytes).map_err(|_| "快照不是 UTF-8 文本".to_string())?,
        current: String::from_utf8(cur_bytes).map_err(|_| "当前文件不是 UTF-8 文本".to_string())?,
    })
}

/// 把 `c0` 形式的标识解析为变更块下标。
fn reject_set(plan: &textdiff::Plan, reject: &[String]) -> Result<HashSet<usize>, String> {
    let mut set = HashSet::new();
    for id in reject {
        let idx = id
            .strip_prefix('c')
            .and_then(|s| s.parse::<usize>().ok())
            .ok_or_else(|| format!("未知的变更块标识: {id}"))?;
        if idx >= plan.block_count() {
            return Err(format!("变更块标识越界: {id}"));
        }
        set.insert(idx);
    }
    Ok(set)
}

/// 纯文本重算:拒绝的块还原快照行,返回(新内容, 接受数, 拒绝数)。
/// 仅测试使用(生产路径 `apply` 内联同样的重算,避免重复解析)。
#[cfg(test)]
pub(crate) fn rebuild_current(
    old: &str,
    current: &str,
    reject: &[String],
) -> Result<(String, usize, usize), String> {
    let plan = textdiff::plan(old, current)?;
    let set = reject_set(&plan, reject)?;
    let out = textdiff::rebuild(&plan, &set);
    Ok((out, plan.block_count() - set.len(), set.len()))
}

/// 审阅单文件;超限 / 二进制降级为提示而不是报错。
pub fn review(checkpoint_id: &str, path: &str) -> Result<ReviewDiff, String> {
    let cp = load_checkpoint(checkpoint_id)?;
    let file = load(&cp, path)?;
    match textdiff::plan(&file.old, &file.current) {
        Ok(plan) => Ok(ReviewDiff {
            path: path.to_string(),
            truncated: false,
            additions: plan.additions,
            deletions: plan.deletions,
            note: None,
            hunks: textdiff::hunks(&plan),
        }),
        Err(msg) => Ok(ReviewDiff {
            path: path.to_string(),
            truncated: true,
            additions: 0,
            deletions: 0,
            note: Some(msg),
            hunks: Vec::new(),
        }),
    }
}

/// 应用:只把拒绝的变更块还原为快照内容,其余保留当前文件。
pub fn apply(checkpoint_id: &str, path: &str, reject: &[String]) -> Result<ApplyReport, String> {
    let cp = load_checkpoint(checkpoint_id)?;
    let file = load(&cp, path)?;
    let plan = textdiff::plan(&file.old, &file.current)?;
    if plan.is_empty() {
        return Ok(ApplyReport {
            path: path.to_string(),
            written: false,
            accepted: 0,
            rejected: 0,
            log_id: None,
            note: Some("文件与检查点没有差异".into()),
        });
    }
    let set = reject_set(&plan, reject)?;
    let content = textdiff::rebuild(&plan, &set);
    let accepted = plan.block_count() - set.len();
    if content == file.current {
        return Ok(ApplyReport {
            path: path.to_string(),
            written: false,
            accepted,
            rejected: set.len(),
            log_id: None,
            note: Some("没有需要写回的改动".into()),
        });
    }
    let entry = store::begin(checkpoint_id, &cp.session_id, path, file.current.as_bytes())?;
    write_file(&file.target, content.as_bytes())?;
    Ok(ApplyReport {
        path: path.to_string(),
        written: true,
        accepted,
        rejected: set.len(),
        log_id: Some(entry.id),
        note: None,
    })
}

/// 撤销一次应用;重复撤销只返回 already,不再写文件。
pub fn undo(log_id: &str) -> Result<UndoReport, String> {
    let entry = store::get(log_id).ok_or_else(|| "撤销记录不存在".to_string())?;
    if entry.undone {
        return Ok(UndoReport {
            path: entry.path,
            restored: false,
            already: true,
            note: Some("该操作已经撤销过".into()),
        });
    }
    let root = crate::fs::paths::resolve_workspace_root(Some(&entry.session_id))
        .map_err(|e| format!("工作区不可用: {e}"))?;
    let target = crate::fs::paths::ensure_within(&root, Path::new(&entry.path))?;
    let bytes = store::read_backup(&entry.id)?;
    write_file(&target, &bytes)?;
    store::mark_undone(&entry.id)?;
    Ok(UndoReport {
        path: entry.path,
        restored: true,
        already: false,
        note: None,
    })
}

/// 会话的逐 hunk 操作日志(新 → 旧)。
pub fn log_list(session_id: Option<&str>) -> Vec<UndoEntry> {
    let mut rows = store::list(session_id);
    rows.sort_by(|a, b| b.created.cmp(&a.created));
    rows
}

/// 先写临时文件再复制覆盖,尽量避免半截内容。
fn write_file(dst: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
    }
    let tmp = dst.with_file_name(format!(
        ".{}.{}.tmp",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    std::fs::write(&tmp, bytes).map_err(|e| format!("写入临时文件失败: {e}"))?;
    let copied = std::fs::copy(&tmp, dst).map_err(|e| format!("写回文件失败: {e}"));
    let _ = std::fs::remove_file(&tmp);
    copied.map(|_| ())
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
