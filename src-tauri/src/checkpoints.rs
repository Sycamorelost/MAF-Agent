//! N2:会话文件检查点与「从这里重来」。
//! 只快照「自上次快照以来被写工具改动过的文件」(由 `mcp::touch` 记录),
//! 单检查点上限 50MB;超限只存清单并标记不可完整回滚。恢复前先比对
//! 「最新检查点快照」与工作区当前内容,发现外部修改即中止并列出文件。

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

/// 每个会话保留的检查点数(LRU)。
pub const MAX_KEEP: usize = 20;
/// 单检查点文件总大小上限(字节)。
pub const MAX_BYTES: i64 = 50 * 1024 * 1024;
/// 表结构(v52 迁移与测试共用)。
pub(crate) const DDL: &str = "CREATE TABLE IF NOT EXISTS session_checkpoints (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL,
  branch_id TEXT NOT NULL DEFAULT 'main',
  message_id TEXT,
  label TEXT NOT NULL DEFAULT '',
  files_json TEXT NOT NULL DEFAULT '[]',
  git_head TEXT,
  size_bytes INTEGER NOT NULL DEFAULT 0,
  complete INTEGER NOT NULL DEFAULT 1,
  created TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_checkpoints_session
  ON session_checkpoints(session_id, branch_id, created);";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SnapshotFile {
    /// 相对工作区根,统一 `/`。
    pub rel: String,
    pub size: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Checkpoint {
    pub id: String,
    pub session_id: String,
    pub branch_id: String,
    pub message_id: Option<String>,
    pub label: String,
    pub created: String,
    pub git_head: Option<String>,
    pub size_bytes: i64,
    /// false = 超限仅存清单,不可完整回滚
    pub complete: bool,
    pub files: Vec<SnapshotFile>,
}

#[derive(Debug, Serialize)]
pub struct RestoreReport {
    pub restored: usize,
    pub deleted: usize,
    /// 无法写回的文件及原因
    pub skipped: Vec<String>,
}

const COLS: &str = "id, session_id, branch_id, message_id, label, files_json, git_head, size_bytes, complete, created";

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Checkpoint> {
    let files_json: String = r.get(5)?;
    Ok(Checkpoint {
        id: r.get(0)?,
        session_id: r.get(1)?,
        branch_id: r.get(2)?,
        message_id: r.get(3)?,
        label: r.get(4)?,
        created: r.get(9)?,
        git_head: r.get(6)?,
        size_bytes: r.get(7)?,
        complete: r.get::<_, i64>(8)? != 0,
        files: serde_json::from_str(&files_json).unwrap_or_default(),
    })
}

fn snapshot_dir(dir_root: &Path, id: &str) -> PathBuf {
    dir_root.join(id).join("files")
}

fn rel_of(root: &Path, abs: &Path) -> Option<String> {
    let rel = abs.strip_prefix(root).ok()?;
    Some(rel.to_string_lossy().replace('\\', "/"))
}

fn git_head(root: &Path) -> Option<String> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// 创建检查点(核心):`written` 为待快照路径(`dir_root` 为检查点存储根);无可快照文件返回 None。
#[allow(clippy::too_many_arguments)]
pub(crate) fn create_with(
    conn: &Connection,
    root: &Path,
    dir_root: &Path,
    session_id: &str,
    branch_id: &str,
    message_id: Option<&str>,
    label: &str,
    written: Vec<PathBuf>,
) -> Result<Option<Checkpoint>, String> {
    let mut files: Vec<SnapshotFile> = Vec::new();
    let mut total = 0i64;
    for p in written {
        let abs = if p.is_absolute() { p } else { root.join(p) };
        let Ok(meta) = std::fs::metadata(&abs) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let Some(rel) = rel_of(root, &abs) else {
            continue;
        };
        total += meta.len() as i64;
        files.push(SnapshotFile {
            rel,
            size: meta.len() as i64,
        });
    }
    if files.is_empty() {
        return Ok(None);
    }
    let id = uuid::Uuid::new_v4().to_string();
    let complete = total <= MAX_BYTES;
    if complete {
        let dst_root = snapshot_dir(dir_root, &id);
        for f in &files {
            let dst = dst_root.join(&f.rel);
            if let Some(parent) = dst.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("创建快照目录失败: {e}"))?;
            }
            std::fs::copy(root.join(&f.rel), &dst)
                .map_err(|e| format!("快照文件失败({}): {e}", f.rel))?;
        }
    }
    let created = chrono::Local::now().to_rfc3339();
    let files_json = serde_json::to_string(&files).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO session_checkpoints
         (id, session_id, branch_id, message_id, label, files_json, git_head, size_bytes, complete, created)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![
            id,
            session_id,
            branch_id,
            message_id,
            label,
            files_json,
            git_head(root),
            total,
            i64::from(complete),
            created
        ],
    )
    .map_err(|e| format!("写入检查点失败: {e}"))?;
    prune_with(conn, dir_root, session_id)?;
    Ok(Some(Checkpoint {
        id,
        session_id: session_id.into(),
        branch_id: branch_id.into(),
        message_id: message_id.map(str::to_string),
        label: label.into(),
        created,
        git_head: git_head(root),
        size_bytes: total,
        complete,
        files,
    }))
}

fn prune_with(conn: &Connection, dir_root: &Path, session_id: &str) -> Result<(), String> {
    let mut st = conn
        .prepare(
            "SELECT id FROM session_checkpoints WHERE session_id=?1
             ORDER BY created DESC LIMIT -1 OFFSET ?2",
        )
        .map_err(|e| e.to_string())?;
    let ids: Vec<String> = st
        .query_map(params![session_id, MAX_KEEP as i64], |r| r.get(0))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    for id in ids {
        let _ = std::fs::remove_dir_all(dir_root.join(&id));
        conn.execute("DELETE FROM session_checkpoints WHERE id=?1", [&id])
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// 读取单个检查点。
pub(crate) fn get_with(conn: &Connection, id: &str) -> Option<Checkpoint> {
    conn.query_row(
        &format!("SELECT {COLS} FROM session_checkpoints WHERE id=?1"),
        [id],
        row,
    )
    .optional()
    .ok()
    .flatten()
}

/// 会话检查点列表(新 → 旧);branch_id 为 None 时不过滤分支。
pub(crate) fn list_with(
    conn: &Connection,
    session_id: &str,
    branch_id: Option<&str>,
) -> Result<Vec<Checkpoint>, String> {
    let (sql, args): (String, Vec<String>) = match branch_id {
        Some(b) => (
            format!(
                "SELECT {COLS} FROM session_checkpoints WHERE session_id=?1 AND branch_id=?2 ORDER BY created DESC"
            ),
            vec![session_id.to_string(), b.to_string()],
        ),
        None => (
            format!(
                "SELECT {COLS} FROM session_checkpoints WHERE session_id=?1 ORDER BY created DESC"
            ),
            vec![session_id.to_string()],
        ),
    };
    let mut st = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = st
        .query_map(rusqlite::params_from_iter(args.iter()), row)
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

/// 恢复核心:以「最新检查点快照 = 工作区当前内容」判定外部修改,不等则中止并返回冲突文件。
pub(crate) fn restore_with(
    conn: &Connection,
    root: &Path,
    dir_root: &Path,
    id: &str,
) -> Result<RestoreReport, String> {
    let target = get_with(conn, id).ok_or_else(|| "检查点不存在".to_string())?;
    if !target.complete {
        return Err("该检查点超过 50MB,仅保存了文件清单,无法完整回滚".into());
    }
    let latest = list_with(conn, &target.session_id, Some(&target.branch_id))?
        .into_iter()
        .next();
    if let Some(latest) = latest.as_ref().filter(|l| l.id != target.id) {
        let mut conflicts = Vec::new();
        for f in &latest.files {
            let cur = std::fs::read(root.join(&f.rel)).ok();
            let snap = std::fs::read(snapshot_dir(dir_root, &latest.id).join(&f.rel)).ok();
            if cur != snap {
                conflicts.push(f.rel.clone());
            }
        }
        if !conflicts.is_empty() {
            return Err(format!(
                "检测到检查点之后的外部修改,已中止恢复:{}",
                conflicts.join("、")
            ));
        }
    }
    let mut restored = 0usize;
    let mut skipped = Vec::new();
    for f in &target.files {
        let dst = root.join(&f.rel);
        if let Some(parent) = dst.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::copy(snapshot_dir(dir_root, &target.id).join(&f.rel), &dst) {
            Ok(_) => restored += 1,
            Err(e) => skipped.push(format!("{}: {e}", f.rel)),
        }
    }
    // 目标之后新建的文件:从工作区移除,保证「完全一致」
    let mut deleted = 0usize;
    if let Some(latest) = latest.filter(|l| l.id != target.id) {
        for f in &latest.files {
            if target.files.iter().any(|t| t.rel == f.rel) {
                continue;
            }
            if std::fs::remove_file(root.join(&f.rel)).is_ok() {
                deleted += 1;
            }
        }
    }
    Ok(RestoreReport {
        restored,
        deleted,
        skipped,
    })
}

fn delete_with(conn: &Connection, dir_root: &Path, id: &str) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(dir_root.join(id));
    conn.execute("DELETE FROM session_checkpoints WHERE id=?1", [id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn lock() -> Result<std::sync::MutexGuard<'static, Connection>, String> {
    crate::db::conn()
        .lock()
        .map_err(|e| format!("db lock 失败: {e}"))
}

/// 创建检查点(仅快照本轮被写过的文件);无写入返回 None。
pub fn create(
    session_id: &str,
    branch_id: &str,
    message_id: Option<&str>,
    label: &str,
) -> Result<Option<Checkpoint>, String> {
    let root = crate::fs::paths::resolve_workspace_root(Some(session_id))
        .map_err(|e| format!("工作区不可用: {e}"))?;
    let written = crate::mcp::touch::take_written(session_id);
    let dir_root = crate::paths::data_dir().join("checkpoints");
    let conn = lock()?;
    create_with(
        &conn, &root, &dir_root, session_id, branch_id, message_id, label, written,
    )
}

/// 会话检查点列表。
pub fn list(session_id: &str, branch_id: Option<&str>) -> Result<Vec<Checkpoint>, String> {
    let conn = lock()?;
    list_with(&conn, session_id, branch_id)
}

/// 恢复到指定检查点。
pub fn restore(id: &str) -> Result<RestoreReport, String> {
    let conn = lock()?;
    let cp = get_with(&conn, id).ok_or_else(|| "检查点不存在".to_string())?;
    let root = crate::fs::paths::resolve_workspace_root(Some(&cp.session_id))
        .map_err(|e| format!("工作区不可用: {e}"))?;
    let dir_root = crate::paths::data_dir().join("checkpoints");
    restore_with(&conn, &root, &dir_root, id)
}

/// 恢复到某条消息之前最近的一个检查点(N2「从这里重来」)。
pub fn restore_to_message(
    session_id: &str,
    branch_id: Option<&str>,
    message_id: i64,
) -> Result<Option<RestoreReport>, String> {
    let conn = lock()?;
    let created: Option<String> = conn
        .query_row(
            "SELECT created FROM messages WHERE id=?1 AND session_id=?2",
            params![message_id, session_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let Some(created) = created else {
        return Err("消息不存在".into());
    };
    let mut st = conn
        .prepare(&format!(
            "SELECT {COLS} FROM session_checkpoints
             WHERE session_id=?1 AND created<=?2 ORDER BY created DESC LIMIT 1"
        ))
        .map_err(|e| e.to_string())?;
    let cp = st
        .query_row(params![session_id, created], row)
        .optional()
        .map_err(|e| e.to_string())?;
    drop(st);
    let Some(cp) = cp else { return Ok(None) };
    let root = crate::fs::paths::resolve_workspace_root(Some(session_id))
        .map_err(|e| format!("工作区不可用: {e}"))?;
    let dir_root = crate::paths::data_dir().join("checkpoints");
    let _ = branch_id;
    restore_with(&conn, &root, &dir_root, &cp.id).map(Some)
}

/// 删除检查点(含磁盘快照)。
pub fn delete(id: &str) -> Result<(), String> {
    let conn = lock()?;
    delete_with(&conn, &crate::paths::data_dir().join("checkpoints"), id)
}

#[cfg(test)]
#[path = "checkpoints_tests.rs"]
mod tests;
