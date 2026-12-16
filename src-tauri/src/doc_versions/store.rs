//! D-01 版本快照的存储层:磁盘文件 + SQLite 索引。
//!
//! 单一文档的版本存放在 `data/versions/{kind}/{key}/`,文件名带毫秒时间戳与
//! UUID 后缀,避免同一秒内多次快照互相覆盖;数据库 `doc_versions` 只存索引、
//! 校验和与源文件路径,正文始终以磁盘快照为准。

use std::fs;
use std::path::{Path, PathBuf};

use chrono::Local;
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};

use super::{MAX_SNAPSHOT_BYTES, VersionMeta};

/// 建表语句(迁移 v57 与测试共用)。
pub(crate) const DDL: &str = "CREATE TABLE IF NOT EXISTS doc_versions (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  kind TEXT NOT NULL,
  doc_id TEXT NOT NULL,
  label TEXT NOT NULL DEFAULT '',
  source_path TEXT NOT NULL DEFAULT '',
  file TEXT NOT NULL,
  size INTEGER NOT NULL DEFAULT 0,
  checksum TEXT NOT NULL DEFAULT '',
  note TEXT NOT NULL DEFAULT '',
  created TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_doc_versions_doc
  ON doc_versions(kind, doc_id, id DESC);";

const COLS: &str = "id, kind, doc_id, label, source_path, file, size, checksum, note, created";

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<VersionMeta> {
    Ok(VersionMeta {
        id: r.get(0)?,
        kind: r.get(1)?,
        doc_id: r.get(2)?,
        label: r.get(3)?,
        source_path: r.get(4)?,
        file: r.get(5)?,
        size: r.get(6)?,
        checksum: r.get(7)?,
        note: r.get(8)?,
        created: r.get(9)?,
    })
}

pub(crate) fn sha256_bytes(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// 文档目录键:kind + doc_id 的稳定哈希,避免 id/路径直接进入文件系统。
fn dir_key(kind: &str, doc_id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(kind.as_bytes());
    hasher.update([0u8]);
    hasher.update(doc_id.as_bytes());
    let hex = format!("{:x}", hasher.finalize());
    hex[..24].to_string()
}

/// 某文档的快照目录。
pub(crate) fn doc_dir(dir_root: &Path, kind: &str, doc_id: &str) -> PathBuf {
    dir_root.join(kind).join(dir_key(kind, doc_id))
}

/// 写入一份快照并登记到数据库。
#[allow(clippy::too_many_arguments)]
pub(crate) fn snapshot_with(
    conn: &Connection,
    dir_root: &Path,
    kind: &str,
    doc_id: &str,
    source_path: &str,
    label: &str,
    content: &str,
    note: &str,
) -> Result<VersionMeta, String> {
    if content.len() > MAX_SNAPSHOT_BYTES {
        return Err(format!(
            "内容超过 {}KB,未生成版本快照",
            MAX_SNAPSHOT_BYTES / 1024
        ));
    }
    let dir = doc_dir(dir_root, kind, doc_id);
    fs::create_dir_all(&dir).map_err(|e| format!("创建版本目录失败: {e}"))?;

    let ts = Local::now().format("%Y%m%d_%H%M%S_%3f");
    let name = format!("{ts}_{}.snapshot", uuid::Uuid::new_v4().simple());
    let path = dir.join(&name);
    let tmp = dir.join(format!("{name}.tmp"));
    fs::write(&tmp, content).map_err(|e| format!("写入版本快照失败: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("保存版本快照失败: {e}")
    })?;

    let created = Local::now().to_rfc3339();
    let size = content.len() as i64;
    let checksum = sha256_bytes(content.as_bytes());
    conn.execute(
        "INSERT INTO doc_versions(kind, doc_id, label, source_path, file, size, checksum, note, created)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![kind, doc_id, label, source_path, name, size, checksum, note, created],
    )
    .map_err(|e| format!("登记版本索引失败: {e}"))?;
    let id = conn.last_insert_rowid();
    Ok(VersionMeta {
        id,
        kind: kind.to_string(),
        doc_id: doc_id.to_string(),
        label: label.to_string(),
        source_path: source_path.to_string(),
        file: name,
        size,
        checksum,
        note: note.to_string(),
        created,
    })
}

/// 列出文档版本(新 → 旧)。
pub(crate) fn list_with(
    conn: &Connection,
    kind: &str,
    doc_id: &str,
) -> Result<Vec<VersionMeta>, String> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {COLS} FROM doc_versions WHERE kind=?1 AND doc_id=?2 ORDER BY id DESC"
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![kind, doc_id], row)
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

pub(crate) fn get_with(conn: &Connection, id: i64) -> Result<Option<VersionMeta>, String> {
    conn.query_row(
        &format!("SELECT {COLS} FROM doc_versions WHERE id=?1"),
        [id],
        row,
    )
    .optional()
    .map_err(|e| e.to_string())
}

/// 最新一份快照(用于变更检测与时间节流)。
pub(crate) fn latest_with(
    conn: &Connection,
    kind: &str,
    doc_id: &str,
) -> Result<Option<VersionMeta>, String> {
    conn.query_row(
        &format!(
            "SELECT {COLS} FROM doc_versions WHERE kind=?1 AND doc_id=?2 ORDER BY id DESC LIMIT 1"
        ),
        params![kind, doc_id],
        row,
    )
    .optional()
    .map_err(|e| e.to_string())
}

/// 读取快照正文;文件缺失或校验和不符都返回错误(恢复前必须先通过)。
pub(crate) fn read_with(
    conn: &Connection,
    dir_root: &Path,
    id: i64,
) -> Result<(VersionMeta, String), String> {
    let meta = get_with(conn, id)?.ok_or_else(|| "版本不存在".to_string())?;
    let path = doc_dir(dir_root, &meta.kind, &meta.doc_id).join(&meta.file);
    let text = fs::read_to_string(&path).map_err(|e| format!("读取版本快照失败: {e}"))?;
    if !meta.checksum.is_empty() && sha256_bytes(text.as_bytes()) != meta.checksum {
        return Err("版本快照校验和不符,已中止".into());
    }
    Ok((meta, text))
}

/// 删除指定版本(索引 + 磁盘文件)。
pub(crate) fn delete_with(conn: &Connection, dir_root: &Path, id: i64) -> Result<(), String> {
    let Some(meta) = get_with(conn, id)? else {
        return Ok(());
    };
    let path = doc_dir(dir_root, &meta.kind, &meta.doc_id).join(&meta.file);
    let _ = fs::remove_file(&path);
    conn.execute("DELETE FROM doc_versions WHERE id=?1", [id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// 清理超出 keep 份的最旧版本。
pub(crate) fn prune_with(
    conn: &Connection,
    dir_root: &Path,
    kind: &str,
    doc_id: &str,
    keep: usize,
) -> Result<usize, String> {
    let keep = keep.max(1) as i64;
    let mut stmt = conn
        .prepare(
            "SELECT id FROM doc_versions WHERE kind=?1 AND doc_id=?2
             ORDER BY id DESC LIMIT -1 OFFSET ?3",
        )
        .map_err(|e| e.to_string())?;
    let stale: Vec<i64> = stmt
        .query_map(params![kind, doc_id, keep], |r| r.get(0))
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<_>>()
        .map_err(|e| e.to_string())?;
    drop(stmt);
    let mut removed = 0;
    for id in stale {
        delete_with(conn, dir_root, id)?;
        removed += 1;
    }
    Ok(removed)
}
