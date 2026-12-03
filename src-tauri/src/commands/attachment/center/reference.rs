use crate::attachment::AttachmentMeta;
use crate::attachment_assets::{
    copy_asset_on, find_asset_by_path_on, get_asset_on, verify_asset_on,
};

/// 从历史快照读取来源元数据，文档解析信息仍由消息快照承载。
pub(crate) fn find_meta_on(
    conn: &rusqlite::Connection,
    message_id: i64,
    path: &str,
) -> Result<(String, AttachmentMeta), String> {
    let (session_id, raw): (String, Option<String>) = conn
        .query_row(
            "SELECT session_id,attachments FROM messages WHERE id=?1",
            [message_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| format!("消息不存在: {e}"))?;
    let metas: Vec<AttachmentMeta> = raw
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    metas
        .into_iter()
        .find(|m| m.path == path)
        .map(|m| (session_id, m))
        .ok_or_else(|| "该消息中未找到此附件".to_string())
}

fn find_meta_by_asset_on(
    conn: &rusqlite::Connection,
    message_id: i64,
    asset_id: &str,
) -> Result<(String, AttachmentMeta), String> {
    let (session_id, raw): (String, Option<String>) = conn
        .query_row(
            "SELECT session_id,attachments FROM messages WHERE id=?1",
            [message_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| format!("消息不存在: {e}"))?;
    raw.as_deref()
        .and_then(|s| serde_json::from_str::<Vec<AttachmentMeta>>(s).ok())
        .unwrap_or_default()
        .into_iter()
        .find(|m| m.asset_id.as_deref() == Some(asset_id))
        .map(|m| (session_id, m))
        .ok_or_else(|| "来源消息中未找到此资产引用".into())
}

/// 复用已解析块；这里只复制会话检索索引，不复制附件字节或重新提取。
pub(crate) fn reuse_parsed_on(
    conn: &rusqlite::Connection,
    source_session: &str,
    target_session: &str,
    mut meta: AttachmentMeta,
) -> Result<(AttachmentMeta, bool), String> {
    let has_chunks = match meta.doc_id.as_deref() {
        Some(doc_id) => conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM doc_chunks WHERE session_id=?1 AND doc_id=?2)",
                rusqlite::params![source_session, doc_id],
                |r| r.get::<_, bool>(0),
            )
            .map_err(|e| e.to_string())?,
        None => false,
    };
    if !has_chunks {
        return Ok((meta, false));
    }
    if source_session != target_session
        && let Some(doc_id) = meta.doc_id.as_deref()
    {
        meta.chunk_count = Some(crate::doc::copy_document(
            conn,
            source_session,
            target_session,
            doc_id,
        )?);
    }
    meta.extract_note = None;
    Ok((meta, true))
}

/// 创建目标会话草稿：只返回共享资产身份，消息发送时才生成引用。
pub(crate) fn reference_asset_on(
    conn: &rusqlite::Connection,
    target_session_id: &str,
    source_message_id: i64,
    asset_id: &str,
) -> Result<AttachmentMeta, String> {
    let asset = get_asset_on(conn, asset_id)?;
    verify_asset_on(conn, &asset)?;
    let (source_session, source) = find_meta_by_asset_on(conn, source_message_id, asset_id)?;
    crate::commands::attachment_quota::check_asset_quota_on(
        conn,
        target_session_id,
        asset_id,
        asset.size,
    )?;
    let (mut out, _) = reuse_parsed_on(conn, &source_session, target_session_id, source)?;
    out.asset_id = Some(asset.id);
    out.reference_id = None;
    out.path = asset.stored_path;
    out.size = asset.size;
    Ok(out)
}

/// 显式创建独立副本：配额按新资产校验，文档解析块仍从来源消息复用。
pub(crate) fn copy_asset_for_reference_on(
    conn: &rusqlite::Connection,
    root: &std::path::Path,
    target_session_id: &str,
    source_message_id: i64,
    asset_id: &str,
) -> Result<AttachmentMeta, String> {
    let source_asset = get_asset_on(conn, asset_id)?;
    verify_asset_on(conn, &source_asset)?;
    let (source_session, source) = find_meta_by_asset_on(conn, source_message_id, asset_id)?;
    let copy_id = format!("copy:{}", uuid::Uuid::new_v4());
    crate::commands::attachment_quota::check_asset_quota_on(
        conn,
        target_session_id,
        &copy_id,
        source_asset.size,
    )?;
    let copy = copy_asset_on(conn, root, &source_asset, &copy_id)?;
    let reused = reuse_parsed_on(conn, &source_session, target_session_id, source);
    let (mut out, _) = match reused {
        Ok(value) => value,
        Err(error) => {
            crate::attachment_assets::delete_asset_on(conn, &copy.id)?;
            let _ = std::fs::remove_file(&copy.stored_path);
            return Err(error);
        }
    };
    out.asset_id = Some(copy.id);
    out.reference_id = None;
    out.path = copy.stored_path;
    out.size = copy.size;
    Ok(out)
}

pub(crate) async fn copy_attachment_from_center(
    target_session_id: String,
    source_message_id: i64,
    asset_id: String,
) -> Result<AttachmentMeta, String> {
    crate::memory::validate_id(&target_session_id)?;
    let root = super::super::meta::attachments_root();
    let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
    copy_asset_for_reference_on(
        &conn,
        &root,
        &target_session_id,
        source_message_id,
        &asset_id,
    )
}

pub(crate) async fn import_attachment_from_center(
    target_session_id: String,
    source_message_id: i64,
    asset_id: String,
) -> Result<AttachmentMeta, String> {
    crate::memory::validate_id(&target_session_id)?;
    let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
    reference_asset_on(&conn, &target_session_id, source_message_id, &asset_id)
}

/// 旧路径入口统一到资产引用，不再按路径重新提取。
pub(crate) async fn insert_attachment_to_session(
    session_id: String,
    path: String,
) -> Result<AttachmentMeta, String> {
    crate::memory::validate_id(&session_id)?;
    let p = std::path::Path::new(&path);
    super::super::meta::ensure_in_attachments_dir(p)?;
    let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
    let asset = find_asset_by_path_on(&conn, &path)?
        .ok_or_else(|| "该附件尚未迁移为资产，请重启后重试".to_string())?;
    let source_message_id: i64 = conn
        .query_row(
            "SELECT message_id FROM attachment_references WHERE asset_id=?1 ORDER BY message_id DESC LIMIT 1",
            [&asset.id],
            |r| r.get(0),
        )
        .map_err(|_| "该资产还没有可复用的来源引用".to_string())?;
    reference_asset_on(&conn, &session_id, source_message_id, &asset.id)
}

#[cfg(test)]
pub(crate) fn display_name_from_path(p: &std::path::Path) -> String {
    let file = p
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".into());
    match file.split_once('_') {
        Some((prefix, rest))
            if !rest.is_empty()
                && prefix.len() >= 8
                && prefix.chars().all(|c| c.is_ascii_digit() || c == '-') =>
        {
            rest.to_string()
        }
        _ => file,
    }
}
