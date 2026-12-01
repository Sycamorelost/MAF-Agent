use std::collections::HashMap;

use serde::Serialize;

use super::super::meta::AttachmentMeta;

/// 会话级文档清单条目(常驻系统提示的 doc manifest / 附件中心解析信息)。
#[derive(Debug, Clone, Serialize)]
pub struct SessionDoc {
    pub doc_id: String,
    pub doc_name: String,
    pub kind: String,
    /// 驻留块数
    pub chunks: i64,
    /// 正文字符数
    pub chars: i64,
    /// 上传时生成的 200 字摘要(可能缺省)
    pub summary: Option<String>,
    /// 首次入库时间
    pub created: String,
}

/// 会话级文档清单:按 doc_id 聚合块数/字符数/时间,并回填上传时的摘要。
/// 摘要不落在 `doc_chunks`,只能从消息附件 JSON 反查(同会话扫描一次)。
pub(crate) fn list_session_docs_on(
    conn: &rusqlite::Connection,
    session_id: &str,
) -> Result<Vec<SessionDoc>, String> {
    let mut summaries: HashMap<String, String> = HashMap::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT attachments FROM messages
                 WHERE session_id=?1 AND attachments IS NOT NULL AND attachments <> '[]'",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(rusqlite::params![session_id], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        for row in rows {
            let raw = row.map_err(|e| e.to_string())?;
            let Ok(list) = serde_json::from_str::<Vec<AttachmentMeta>>(&raw) else {
                continue;
            };
            for m in list {
                if let (Some(id), Some(sum)) = (m.doc_id, m.summary) {
                    summaries.entry(id).or_insert(sum);
                }
            }
        }
    }

    let mut stmt = conn
        .prepare(
            "SELECT doc_id, doc_name, kind, COUNT(*), COALESCE(SUM(length(content)),0), MIN(created)
             FROM doc_chunks WHERE session_id=?1
             GROUP BY doc_id, doc_name, kind ORDER BY MIN(id)",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(rusqlite::params![session_id], |r| {
            Ok(SessionDoc {
                doc_id: r.get(0)?,
                doc_name: r.get(1)?,
                kind: r.get(2)?,
                chunks: r.get(3)?,
                chars: r.get(4)?,
                summary: None,
                created: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;
    let mut out: Vec<SessionDoc> = rows.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
    for d in out.iter_mut() {
        d.summary = summaries.get(&d.doc_id).cloned();
    }
    Ok(out)
}
