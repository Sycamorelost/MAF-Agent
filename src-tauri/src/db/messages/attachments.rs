use std::collections::HashSet;

use rusqlite::Connection;

use crate::attachment::AttachmentMeta;

/// 在消息事务内把资产草稿绑定为引用，并回写兼容展示快照。
pub(super) fn sync_on(
    conn: &Connection,
    message_id: i64,
    session_id: &str,
    raw: Option<&str>,
) -> Result<Option<String>, String> {
    let Some(raw) = raw else { return Ok(None) };
    let Ok(metas) = serde_json::from_str::<Vec<AttachmentMeta>>(raw) else {
        return Ok(Some(raw.to_string()));
    };
    if !metas.iter().any(|m| m.asset_id.is_some()) {
        return Ok(Some(raw.to_string()));
    }
    let created: String = conn
        .query_row(
            "SELECT created FROM messages WHERE id=?1",
            [message_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    let mut normalized = Vec::with_capacity(metas.len());
    let mut seen = HashSet::new();
    for mut meta in metas {
        let Some(asset_id) = meta.asset_id.clone() else {
            normalized.push(meta);
            continue;
        };
        if !seen.insert(asset_id.clone()) {
            continue;
        }
        let asset = crate::attachment_assets::get_asset_on(conn, &asset_id)
            .map_err(|_| format!("附件资产不存在，请重新选择: {}", meta.name))?;
        crate::attachment_assets::verify_asset_on(conn, &asset)?;
        let reference_id = uuid::Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO attachment_references(id,asset_id,session_id,message_id,display_name,created)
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
        .map_err(|e| format!("保存附件引用失败: {e}"))?;
        meta.reference_id = Some(reference_id);
        meta.path = asset.stored_path;
        meta.size = asset.size;
        normalized.push(meta);
    }
    let json = serde_json::to_string(&normalized).map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE messages SET attachments=?1 WHERE id=?2",
        rusqlite::params![json, message_id],
    )
    .map_err(|e| format!("更新附件展示快照失败: {e}"))?;
    Ok(Some(json))
}
