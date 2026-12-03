use std::collections::HashMap;

use serde::Serialize;

use crate::attachment::AttachmentMeta;
use crate::attachment_assets::{ASSET_COLUMNS, AssetRecord, asset_from_row};

#[derive(Debug, Clone, Serialize)]
pub struct AttachmentReference {
    pub id: String,
    pub message_id: i64,
    pub session_id: String,
    pub session_title: String,
    pub branch_id: String,
    pub display_name: String,
    pub created: String,
}

/// 中心一项代表一个内容资产；顶层来源是最近引用，便于兼容定位和预览。
#[derive(Debug, Clone, Serialize)]
pub struct AttachmentEntry {
    pub asset_id: String,
    pub reference_count: usize,
    pub references: Vec<AttachmentReference>,
    pub available: bool,
    pub message_id: i64,
    pub session_id: String,
    pub session_title: String,
    pub branch_id: String,
    pub created: String,
    pub meta: AttachmentMeta,
    /// 以下为「解析元数据」:未解析 / 图片 / 丢失文件时均为 None
    pub parse_lang: Option<String>,
    pub chunk_target: Option<i64>,
    pub chunk_overlap: Option<i64>,
    pub doc_chars: Option<i64>,
    pub page_count: Option<i64>,
    pub section_count: Option<i64>,
    pub parsed_at: Option<String>,
    pub retrieval_signal: Option<String>,
}

#[derive(Debug)]
struct ReferenceRow {
    view: AttachmentReference,
    attachments: Option<String>,
}

pub(crate) fn list_all_on(conn: &rusqlite::Connection) -> Result<Vec<AttachmentEntry>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT r.id,r.asset_id,r.session_id,COALESCE(s.title,''),m.branch_id,
                    r.message_id,r.display_name,r.created,m.attachments
             FROM attachment_references r
             JOIN sessions s ON s.id=r.session_id
             JOIN messages m ON m.id=r.message_id
             ORDER BY m.id DESC,r.id DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(1)?,
                ReferenceRow {
                    view: AttachmentReference {
                        id: r.get(0)?,
                        message_id: r.get(5)?,
                        session_id: r.get(2)?,
                        session_title: r.get(3)?,
                        branch_id: r.get(4)?,
                        display_name: r.get(6)?,
                        created: r.get(7)?,
                    },
                    attachments: r.get(8)?,
                },
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut grouped: HashMap<String, Vec<ReferenceRow>> = HashMap::new();
    for row in rows {
        let (asset_id, reference) = row.map_err(|e| e.to_string())?;
        grouped.entry(asset_id).or_default().push(reference);
    }
    drop(stmt);

    let mut stmt = conn
        .prepare(&format!(
            "SELECT {ASSET_COLUMNS} FROM attachment_assets a
             WHERE EXISTS(SELECT 1 FROM attachment_references r WHERE r.asset_id=a.id)"
        ))
        .map_err(|e| e.to_string())?;
    let assets = stmt
        .query_map([], asset_from_row)
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(assets.len());
    let doc_stats = crate::doc::stats::all_on(conn)?;
    let doc_samples = crate::doc::stats::samples_on(conn)?;
    for asset in assets {
        let Some(mut refs) = grouped.remove(&asset.id) else {
            continue;
        };
        let latest = refs.remove(0);
        let mut all = Vec::with_capacity(refs.len() + 1);
        all.push(latest.view.clone());
        all.extend(refs.into_iter().map(|r| r.view));
        let meta = snapshot_meta(&asset, &latest);
        let key = meta
            .doc_id
            .as_ref()
            .map(|doc_id| (latest.view.session_id.clone(), doc_id.clone()));
        let stats = key.as_ref().and_then(|k| doc_stats.get(k));
        let sample = key.as_ref().and_then(|k| doc_samples.get(k));
        let parsed = stats.filter(|s| s.chars > 0);
        out.push(AttachmentEntry {
            asset_id: asset.id.clone(),
            reference_count: all.len(),
            references: all,
            available: asset.available,
            message_id: latest.view.message_id,
            session_id: latest.view.session_id,
            session_title: latest.view.session_title,
            branch_id: latest.view.branch_id,
            created: latest.view.created,
            parse_lang: parsed
                .and(sample)
                .map(|s| crate::doc::stats::detect_lang(s).to_string()),
            chunk_target: parsed.map(|_| crate::doc::CHUNK_TARGET as i64),
            chunk_overlap: parsed.map(|_| 0),
            doc_chars: parsed.map(|s| s.chars),
            page_count: parsed.map(|s| s.pages).filter(|n| *n > 0),
            section_count: parsed.map(|s| s.sections).filter(|n| *n > 0),
            parsed_at: parsed
                .map(|s| s.parsed_at.clone())
                .filter(|s| !s.is_empty()),
            retrieval_signal: parsed.map(|_| "词法（本地）".to_string()),
            meta,
        });
    }
    out.sort_by_key(|entry| std::cmp::Reverse(entry.message_id));
    Ok(out)
}

fn snapshot_meta(asset: &AssetRecord, latest: &ReferenceRow) -> AttachmentMeta {
    let mut meta = latest
        .attachments
        .as_deref()
        .and_then(|raw| serde_json::from_str::<Vec<AttachmentMeta>>(raw).ok())
        .unwrap_or_default()
        .into_iter()
        .find(|m| {
            m.reference_id.as_deref() == Some(latest.view.id.as_str())
                || m.asset_id.as_deref() == Some(asset.id.as_str())
        })
        .unwrap_or_else(|| AttachmentMeta {
            name: latest.view.display_name.clone(),
            path: asset.stored_path.clone(),
            kind: asset.kind.clone(),
            size: asset.size,
            extracted_text: None,
            doc_id: None,
            chunk_count: None,
            summary: None,
            extract_note: (!asset.available).then(|| "附件文件已丢失".into()),
            asset_id: Some(asset.id.clone()),
            reference_id: Some(latest.view.id.clone()),
        });
    meta.asset_id = Some(asset.id.clone());
    meta.reference_id = Some(latest.view.id.clone());
    meta.path = asset.stored_path.clone();
    meta.size = asset.size;
    meta
}

pub(crate) async fn list_all_attachments() -> Result<Vec<AttachmentEntry>, String> {
    let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
    list_all_on(&conn)
}
