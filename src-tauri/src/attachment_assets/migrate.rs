use std::collections::HashSet;
use std::path::Path;

use rusqlite::Connection;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::attachment::AttachmentMeta;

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
