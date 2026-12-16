use crate::attachment::AttachmentMeta;
use crate::attachment_assets::{delete_asset_on, find_asset_by_path_on};

pub(crate) fn remove_from_message_on(
    conn: &rusqlite::Connection,
    message_id: i64,
    path: &str,
) -> Result<Vec<AttachmentMeta>, String> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT attachments FROM messages WHERE id=?1",
            [message_id],
            |r| r.get(0),
        )
        .map_err(|e| format!("消息不存在: {e}"))?;
    let mut metas: Vec<AttachmentMeta> = raw
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let mut removed = Vec::new();
    metas.retain(|m| {
        if m.path == path {
            removed.push(m.clone());
            false
        } else {
            true
        }
    });
    if removed.is_empty() {
        return Err("该消息中未找到此附件".into());
    }
    let new_json: Option<String> = if metas.is_empty() {
        None
    } else {
        Some(serde_json::to_string(&metas).map_err(|e| e.to_string())?)
    };
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE messages SET attachments=?1 WHERE id=?2",
        rusqlite::params![new_json, message_id],
    )
    .map_err(|e| format!("更新消息附件失败: {e}"))?;
    for meta in &removed {
        if let Some(asset_id) = meta.asset_id.as_deref() {
            tx.execute(
                "DELETE FROM attachment_references WHERE message_id=?1 AND asset_id=?2",
                rusqlite::params![message_id, asset_id],
            )
            .map_err(|e| format!("删除附件引用失败: {e}"))?;
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(removed)
}

pub(crate) fn count_doc_id_refs_on(
    conn: &rusqlite::Connection,
    session_id: &str,
    doc_id: &str,
) -> Result<usize, String> {
    let mut stmt = conn
        .prepare(
            "SELECT attachments FROM messages
             WHERE session_id=?1 AND attachments IS NOT NULL AND attachments<>'[]'",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([session_id], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?;
    let mut n = 0;
    for row in rows {
        let raw = row.map_err(|e| e.to_string())?;
        if let Ok(list) = serde_json::from_str::<Vec<AttachmentMeta>>(&raw) {
            n += list
                .iter()
                .filter(|m| m.doc_id.as_deref() == Some(doc_id))
                .count();
        }
    }
    Ok(n)
}

pub(crate) fn count_references_on(
    conn: &rusqlite::Connection,
    path: &str,
) -> Result<usize, String> {
    let mut n = match find_asset_by_path_on(conn, path)? {
        Some(asset) => conn
            .query_row(
                "SELECT COUNT(*) FROM attachment_references WHERE asset_id=?1",
                [&asset.id],
                |r| r.get::<_, i64>(0),
            )
            .map_err(|e| e.to_string())? as usize,
        None => 0,
    };
    let mut stmt = conn
        .prepare(
            "SELECT attachments FROM messages WHERE attachments IS NOT NULL AND attachments<>'[]'",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?;
    for row in rows {
        let raw = row.map_err(|e| e.to_string())?;
        if let Ok(list) = serde_json::from_str::<Vec<AttachmentMeta>>(&raw) {
            n += list
                .iter()
                .filter(|m| m.asset_id.is_none() && m.path == path)
                .count();
        }
    }
    Ok(n)
}

/// 删除一条来源引用；返回该资产在全库的剩余引用数。
pub(crate) fn delete_one_on(
    conn: &rusqlite::Connection,
    message_id: i64,
    path: &str,
) -> Result<usize, String> {
    let removed = remove_from_message_on(conn, message_id, path)?;
    let session_id: String = conn
        .query_row(
            "SELECT session_id FROM messages WHERE id=?1",
            [message_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    for meta in &removed {
        if let Some(doc_id) = meta.doc_id.as_deref()
            && count_doc_id_refs_on(conn, &session_id, doc_id)? == 0
        {
            crate::doc::service::purge(conn, &session_id, doc_id)?;
        }
    }
    match removed.first().and_then(|m| m.asset_id.as_deref()) {
        Some(asset_id) => conn
            .query_row(
                "SELECT COUNT(*) FROM attachment_references WHERE asset_id=?1",
                [asset_id],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n as usize)
            .map_err(|e| e.to_string()),
        None => count_references_on(conn, path),
    }
}

/// 最后一条引用经调用方确认后，清理资产记录和物理字节。
pub(crate) fn delete_with_file_on(
    conn: &rusqlite::Connection,
    message_id: i64,
    path: &str,
) -> Result<usize, String> {
    let asset = find_asset_by_path_on(conn, path)?;
    let refs = delete_one_on(conn, message_id, path)?;
    if refs == 0 {
        if let Some(asset) = asset {
            let p = std::path::Path::new(&asset.stored_path);
            if p.exists() {
                std::fs::remove_file(p).map_err(|e| format!("删除附件文件失败: {e}"))?;
            }
            delete_asset_on(conn, &asset.id)?;
        } else {
            let p = std::path::Path::new(path);
            if p.exists() {
                std::fs::remove_file(p).map_err(|e| format!("删除附件文件失败: {e}"))?;
            }
        }
    }
    Ok(refs)
}

pub(crate) async fn delete_attachment(message_id: i64, path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    super::super::meta::ensure_in_attachments_dir(p)?;
    let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
    delete_with_file_on(&conn, message_id, &path)?;
    Ok(())
}
