//! W6 D-01:笔记 / 导出产物版本历史。
//!
//! - 快照按 `kind`(`note` / `deliverable`)+ `doc_id` 归档到 `data/versions/`;
//! - SQLite `doc_versions` 只存索引与 SHA-256,正文以磁盘快照为准;
//! - 恢复前先把当前内容快照一次,再原子替换;校验失败或写入失败不覆盖原文件;
//! - 行级 diff 复用 D-04 的 `hunks::textdiff`(LCS),不新增依赖;
//! - 自动快照默认关闭,保留份数与最短间隔可配置。

mod settings;
mod store;
#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Path, PathBuf};

use chrono::Local;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

pub use settings::{SIZE_TRIGGER_BYTES, VersionConfig, load_config, save_config};

/// 建表语句(迁移 v57 与测试共用)。
pub(crate) use store::DDL;

/// 单份快照的正文上限;超过时提示改用检查点/备份,避免版本目录失控。
pub const MAX_SNAPSHOT_BYTES: usize = 512 * 1024;

/// 一条版本索引(不含正文)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionMeta {
    pub id: i64,
    pub kind: String,
    pub doc_id: String,
    pub label: String,
    pub source_path: String,
    /// 快照文件名(位于 data/versions/{kind}/{key}/ 下)
    pub file: String,
    pub size: i64,
    pub checksum: String,
    pub note: String,
    pub created: String,
}

/// 两个版本(或版本 ↔ 当前文件)之间的行级差异。
#[derive(Debug, Clone, Serialize)]
pub struct VersionDiff {
    pub version: VersionMeta,
    /// None = 与当前文件比较
    pub base: Option<VersionMeta>,
    pub additions: u32,
    pub deletions: u32,
    pub truncated: bool,
    pub note: Option<String>,
    pub hunks: Vec<crate::hunks::ReviewHunk>,
}

/// 恢复结果。
#[derive(Debug, Clone, Serialize)]
pub struct RestoreReport {
    pub path: String,
    pub restored: bool,
    /// 恢复前自动保存的「当前内容」版本 id
    pub snapshot_id: Option<i64>,
    pub note: Option<String>,
}

/// 版本根目录:`<data>/versions`。
pub fn versions_root() -> PathBuf {
    crate::paths::data_dir().join("versions")
}

fn lock() -> Result<std::sync::MutexGuard<'static, Connection>, String> {
    crate::db::conn()
        .lock()
        .map_err(|e| format!("db lock 失败: {e}"))
}

fn validate_kind(kind: &str) -> Result<(), String> {
    if kind == "note" || kind == "deliverable" {
        Ok(())
    } else {
        Err(format!("不支持的版本类型: {kind}"))
    }
}

/// 手动保存一份版本快照。
#[allow(clippy::too_many_arguments)]
pub fn snapshot(
    kind: &str,
    doc_id: &str,
    source_path: &str,
    label: &str,
    content: &str,
    note: &str,
) -> Result<VersionMeta, String> {
    validate_kind(kind)?;
    let cfg = load_config(&crate::paths::data_dir());
    let conn = lock()?;
    let dir_root = versions_root();
    let meta = store::snapshot_with(
        &conn,
        &dir_root,
        kind,
        doc_id,
        source_path,
        label,
        content,
        note,
    )?;
    store::prune_with(&conn, &dir_root, kind, doc_id, cfg.keep)?;
    Ok(meta)
}

/// 列表(新 → 旧)。
pub fn list(kind: &str, doc_id: &str) -> Result<Vec<VersionMeta>, String> {
    validate_kind(kind)?;
    let conn = lock()?;
    store::list_with(&conn, kind, doc_id)
}

/// 读取单条版本索引。
pub fn get(version_id: i64) -> Result<Option<VersionMeta>, String> {
    let conn = lock()?;
    store::get_with(&conn, version_id)
}

/// 读取快照正文。
pub fn read(version_id: i64) -> Result<String, String> {
    let conn = lock()?;
    store::read_with(&conn, &versions_root(), version_id).map(|(_, text)| text)
}

/// 行级 diff:`base_id` 为空时与源文件当前内容比较。
pub fn diff(version_id: i64, base_id: Option<i64>) -> Result<VersionDiff, String> {
    let conn = lock()?;
    diff_with(&conn, &versions_root(), version_id, base_id)
}

pub(crate) fn diff_with(
    conn: &Connection,
    dir_root: &Path,
    version_id: i64,
    base_id: Option<i64>,
) -> Result<VersionDiff, String> {
    let (version, new_text) = store::read_with(conn, dir_root, version_id)?;
    let (base_meta, old_text) = if let Some(bid) = base_id {
        let (meta, text) = store::read_with(conn, dir_root, bid)?;
        (Some(meta), text)
    } else {
        let text = if version.source_path.trim().is_empty() {
            String::new()
        } else {
            fs::read_to_string(&version.source_path).unwrap_or_default()
        };
        (None, text)
    };
    match crate::hunks::textdiff::plan(&old_text, &new_text) {
        Ok(plan) => {
            let hunks = crate::hunks::textdiff::hunks(&plan);
            Ok(VersionDiff {
                version,
                base: base_meta,
                additions: plan.additions,
                deletions: plan.deletions,
                truncated: false,
                note: None,
                hunks,
            })
        }
        Err(e) => Ok(VersionDiff {
            version,
            base: base_meta,
            additions: 0,
            deletions: 0,
            truncated: true,
            note: Some(e),
            hunks: Vec::new(),
        }),
    }
}

/// 恢复到指定版本。
pub fn restore(version_id: i64) -> Result<RestoreReport, String> {
    let cfg = load_config(&crate::paths::data_dir());
    let conn = lock()?;
    restore_with(&conn, &versions_root(), version_id, cfg.keep)
}

pub(crate) fn restore_with(
    conn: &Connection,
    dir_root: &Path,
    version_id: i64,
    keep: usize,
) -> Result<RestoreReport, String> {
    let (meta, text) = store::read_with(conn, dir_root, version_id)?;
    let target = PathBuf::from(meta.source_path.trim());
    if meta.source_path.trim().is_empty() {
        return Err("该版本没有源文件路径,无法恢复".into());
    }
    if let Some(parent) = target.parent()
        && !parent.as_os_str().is_empty()
        && !parent.exists()
    {
        return Err(format!("源文件目录不存在: {}", parent.display()));
    }

    // 先保存当前内容;读取或快照失败即中止,绝不覆盖原文件。
    let current = if target.exists() {
        Some(fs::read_to_string(&target).map_err(|e| format!("读取当前文件失败,已中止: {e}"))?)
    } else {
        None
    };
    let snapshot_id = match &current {
        Some(cur) if cur != &text => {
            let saved = store::snapshot_with(
                conn,
                dir_root,
                &meta.kind,
                &meta.doc_id,
                &meta.source_path,
                &meta.label,
                cur,
                "恢复前自动快照",
            )?;
            let _ = store::prune_with(conn, dir_root, &meta.kind, &meta.doc_id, keep);
            Some(saved.id)
        }
        _ => None,
    };

    write_replacing(&target, &text)?;
    Ok(RestoreReport {
        path: meta.source_path,
        restored: true,
        snapshot_id,
        note: None,
    })
}

/// 原子替换:先写临时文件,再与原文件交换;任一步失败都回滚,保留原内容。
fn write_replacing(target: &Path, content: &str) -> Result<(), String> {
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| "目标路径无父目录".to_string())?;
    fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
    let stamp = uuid::Uuid::new_v4().simple();
    let tmp = parent.join(format!(".docver-{stamp}.tmp"));
    fs::write(&tmp, content).map_err(|e| format!("写入临时文件失败: {e}"))?;

    let had_old = target.exists();
    let backup = parent.join(format!(".docver-{stamp}.bak"));
    if had_old && let Err(e) = fs::rename(target, &backup) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("暂存原文件失败: {e}"));
    }
    if let Err(e) = fs::rename(&tmp, target) {
        let _ = fs::remove_file(&tmp);
        if had_old {
            let _ = fs::rename(&backup, target);
        }
        return Err(format!("写回原文件失败: {e}"));
    }
    if had_old {
        let _ = fs::remove_file(&backup);
    }
    Ok(())
}

/// 删除一个历史版本。
pub fn delete(version_id: i64) -> Result<(), String> {
    let conn = lock()?;
    store::delete_with(&conn, &versions_root(), version_id)
}

/// 自动快照(设置关闭时不做任何事)。
#[allow(clippy::too_many_arguments)]
pub(crate) fn auto_snapshot_with(
    conn: &Connection,
    dir_root: &Path,
    cfg: &VersionConfig,
    kind: &str,
    doc_id: &str,
    source_path: &str,
    label: &str,
    content: &str,
) -> Result<Option<VersionMeta>, String> {
    if !cfg.auto_snapshot || content.len() > MAX_SNAPSHOT_BYTES {
        return Ok(None);
    }
    if let Some(latest) = store::latest_with(conn, kind, doc_id)? {
        if latest.checksum == store::sha256_bytes(content.as_bytes()) {
            return Ok(None);
        }
        let elapsed = chrono::DateTime::parse_from_rfc3339(&latest.created)
            .ok()
            .map(|t| (Local::now() - t.with_timezone(&Local)).num_minutes())
            .unwrap_or(i64::MAX);
        let delta = (content.len() as i64 - latest.size).unsigned_abs() as i64;
        if elapsed < cfg.min_interval_minutes as i64 && delta < SIZE_TRIGGER_BYTES {
            return Ok(None);
        }
    }
    let meta = store::snapshot_with(
        conn,
        dir_root,
        kind,
        doc_id,
        source_path,
        label,
        content,
        "自动快照",
    )?;
    store::prune_with(conn, dir_root, kind, doc_id, cfg.keep)?;
    Ok(Some(meta))
}

/// 笔记保存后的自动快照入口;任何失败只记日志,不影响保存本身。
pub fn auto_after_save(note_id: &str, source_path: &Path, label: &str, content: &str) {
    let data_dir = crate::paths::data_dir();
    let cfg = load_config(&data_dir);
    if !cfg.auto_snapshot {
        return;
    }
    let Ok(conn) = crate::db::conn().lock() else {
        log::warn!("[versions] 数据库不可用,跳过笔记自动快照");
        return;
    };
    let source = source_path.to_string_lossy().to_string();
    if let Err(e) = auto_snapshot_with(
        &conn,
        &versions_root(),
        &cfg,
        "note",
        note_id,
        &source,
        label,
        content,
    ) {
        log::warn!("[versions] 笔记 {note_id} 自动快照失败: {e}");
    }
}
