use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::attachment::{AttachmentMeta, sanitize_name};

use super::{AssetRecord, find_asset_on, insert_asset_on, normalize_path, sha256_file};

#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct MigrationReport {
    pub messages: usize,
    pub entries: usize,
    pub assets: usize,
    pub references: usize,
    pub offline: usize,
}

pub(crate) fn migrate_legacy(conn: &Connection) -> Result<MigrationReport, String> {
    let root = crate::paths::data_dir().join("attachments");
    migrate_legacy_from(conn, &root)
}

/// 把历史消息 JSON 幂等迁移为资产/引用；原 JSON 保留为展示快照。
pub(crate) fn migrate_legacy_from(
    conn: &Connection,
    root: &Path,
) -> Result<MigrationReport, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id,session_id,created,attachments FROM messages
             WHERE attachments IS NOT NULL AND attachments<>'[]' ORDER BY id ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    drop(stmt);

    let mut report = MigrationReport::default();
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    for (message_id, session_id, created, raw) in rows {
        let Ok(metas) = serde_json::from_str::<Vec<AttachmentMeta>>(&raw) else {
            continue;
        };
        report.messages += 1;
        report.entries += metas.len();
        let mut normalized = Vec::with_capacity(metas.len());
        let mut seen = HashSet::new();
        for mut meta in metas {
            let existing = match meta.asset_id.as_deref() {
                Some(id) => find_asset_on(&tx, id)?,
                None => None,
            };
            let asset = match existing {
                Some(asset) => asset,
                None => resolve_historical_asset(&tx, root, &meta, &created, &mut report)?,
            };
            if !seen.insert(asset.id.clone()) {
                continue;
            }
            let reference_id = existing_reference(&tx, message_id, &asset.id)?
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
            tx.execute(
                "INSERT OR IGNORE INTO attachment_references(id,asset_id,session_id,message_id,display_name,created)
                 VALUES(?1,?2,?3,?4,?5,?6)",
                rusqlite::params![
                    reference_id,
                    asset.id,
                    session_id,
                    message_id,
                    meta.name,
                    created
                ],
            )
            .map_err(|e| format!("迁移附件引用失败: {e}"))?;
            report.references += 1;
            meta.asset_id = Some(asset.id);
            meta.reference_id = Some(reference_id);
            meta.path = asset.stored_path;
            meta.size = asset.size;
            normalized.push(meta);
        }
        let json = serde_json::to_string(&normalized).map_err(|e| e.to_string())?;
        tx.execute(
            "UPDATE messages SET attachments=?1 WHERE id=?2",
            rusqlite::params![json, message_id],
        )
        .map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    report.assets = conn
        .query_row("SELECT COUNT(*) FROM attachment_assets", [], |r| {
            r.get::<_, i64>(0)
        })
        .map_err(|e| e.to_string())? as usize;
    report.references = conn
        .query_row("SELECT COUNT(*) FROM attachment_references", [], |r| {
            r.get::<_, i64>(0)
        })
        .map_err(|e| e.to_string())? as usize;
    report.offline = conn
        .query_row(
            "SELECT COUNT(*) FROM attachment_assets WHERE available=0",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map_err(|e| e.to_string())? as usize;
    Ok(report)
}

fn existing_reference(
    conn: &Connection,
    message_id: i64,
    asset_id: &str,
) -> Result<Option<String>, String> {
    use rusqlite::OptionalExtension;
    conn.query_row(
        "SELECT id FROM attachment_references WHERE message_id=?1 AND asset_id=?2",
        rusqlite::params![message_id, asset_id],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| e.to_string())
}

fn resolve_historical_asset(
    conn: &Connection,
    root: &Path,
    meta: &AttachmentMeta,
    created: &str,
    report: &mut MigrationReport,
) -> Result<AssetRecord, String> {
    let original = Path::new(&meta.path);
    let canonical = original.canonicalize().ok();
    let canonical_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let readable = canonical
        .as_ref()
        .is_some_and(|p| p.starts_with(canonical_root) && p.is_file());
    let (id, hash, stored_path, size, available, verified) = if readable {
        let path = canonical.unwrap();
        let hash = sha256_file(&path)?;
        let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
        (
            hash.clone(),
            Some(hash),
            path.to_string_lossy().into_owned(),
            size,
            true,
            Some(chrono::Local::now().to_rfc3339()),
        )
    } else {
        let normalized = normalize_path(original);
        let id = format!("missing:{:x}", Sha256::digest(normalized.as_bytes()));
        report.offline += 1;
        (id, None, meta.path.clone(), meta.size, false, None)
    };
    if let Some(existing) = find_asset_on(conn, &id)? {
        return Ok(existing);
    }
    let asset = AssetRecord {
        id,
        sha256: hash,
        stored_path,
        display_name: meta.name.clone(),
        kind: meta.kind.clone(),
        mime: None,
        size,
        created: created.into(),
        last_verified: verified,
        available,
    };
    insert_asset_on(conn, &asset)?;
    report.assets += 1;
    Ok(asset)
}

/// 文献模块删除后的兼容清理：把 `<data>/literature/files` 下的历史字节搬回附件目录。
///
/// 只处理 `stored_path` 落在旧文献目录内的资产，搬移后同步路径；旧库若仍有 `scope` 列，
/// 一并改回 `attachment`。单个失败跳过，不阻断启动；重复执行结果不变。
pub(crate) fn adopt_literature_files(conn: &Connection, data_dir: &Path) -> Result<usize, String> {
    let legacy_root = normalize_path(&data_dir.join("literature").join("files"));
    let has_scope: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('attachment_assets') WHERE name='scope'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let sql = if has_scope > 0 {
        "UPDATE attachment_assets SET stored_path=?2,scope='attachment' WHERE id=?1"
    } else {
        "UPDATE attachment_assets SET stored_path=?2 WHERE id=?1"
    };
    let mut stmt = conn
        .prepare("SELECT id,stored_path,display_name,sha256 FROM attachment_assets")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    drop(stmt);

    let mut moved = 0usize;
    for (id, stored_path, display_name, sha256) in rows {
        let source = PathBuf::from(&stored_path);
        if !normalize_path(&source).starts_with(&legacy_root) {
            continue;
        }
        let Some(digest) = sha256.filter(|d| d.len() >= 2) else {
            continue;
        };
        let dir = data_dir
            .join("attachments")
            .join("assets")
            .join(&digest[..2]);
        std::fs::create_dir_all(&dir).map_err(|e| format!("创建附件目录失败: {e}"))?;
        let target = dir.join(format!("{digest}_{}", sanitize_name(&display_name)));
        if source.exists() && source != target {
            if target.exists() {
                let _ = std::fs::remove_file(&source);
            } else if std::fs::rename(&source, &target).is_err() {
                std::fs::copy(&source, &target).map_err(|e| format!("迁移文献文件失败: {e}"))?;
                let _ = std::fs::remove_file(&source);
            }
        }
        let path = target.canonicalize().unwrap_or(target);
        conn.execute(sql, rusqlite::params![id, path.to_string_lossy()])
            .map_err(|e| e.to_string())?;
        moved += 1;
    }
    Ok(moved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adopts_legacy_literature_files_once() {
        let data = std::env::temp_dir().join(format!("maf-adopt-{}", uuid::Uuid::new_v4()));
        let legacy = data.join("literature").join("files").join("ab");
        std::fs::create_dir_all(&legacy).unwrap();
        let src = legacy.join("p.pdf");
        std::fs::write(&src, b"pdf-bytes").unwrap();

        let conn = Connection::open_in_memory().unwrap();
        crate::db::schema::migrate(&conn).unwrap();
        let digest = super::super::sha256_bytes(b"pdf-bytes");
        conn.execute(
            "INSERT INTO attachment_assets(id,sha256,stored_path,display_name,kind,size,created,available)
             VALUES(?1,?2,?3,'p.pdf','pdf',9,'now',1)",
            rusqlite::params![format!("lit:{digest}"), digest, src.to_string_lossy()],
        )
        .unwrap();

        assert_eq!(adopt_literature_files(&conn, &data).unwrap(), 1);
        let path: String = conn
            .query_row("SELECT stored_path FROM attachment_assets", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(path.contains("attachments"), "{path}");
        assert!(Path::new(&path).exists(), "文件应已落盘");
        assert!(!src.exists(), "旧路径应已清理");
        assert_eq!(adopt_literature_files(&conn, &data).unwrap(), 0, "幂等");
        std::fs::remove_dir_all(&data).unwrap();
    }
}
