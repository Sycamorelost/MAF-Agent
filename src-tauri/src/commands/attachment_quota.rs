//! 附件会话配额:统计单会话去重后的附件用量,并在保存/复用前做权威校验。
//!
//! 用量按「资产 id / 历史路径」去重；共享引用不重复，显式 copy id 独立计量。
//! 配额上限来自设置(`attachment_session_max_files` / `attachment_session_max_mb`),
//! 每次写入前读取,改设置后即时生效。

use std::collections::HashSet;

use crate::commands::attachment::AttachmentMeta;
use crate::settings::{AttachmentQuota, MAX_ATTACHMENT_SESSION_MAX_MB};

/// 单会话附件用量(去重)。
#[derive(Debug, Clone, Default)]
pub struct SessionUsage {
    /// 去重后的文件数
    pub files: usize,
    /// 去重后的总字节数
    pub bytes: u64,
    /// 已计入用量的历史路径集合
    pub paths: HashSet<String>,
    /// 按资产 id 去重；同散列但不同 copy id 的独立副本分别计量
    pub asset_ids: HashSet<String>,
}

/// 统计某会话的附件用量(按路径去重)。可测试核心。
pub(crate) fn session_usage_on(
    conn: &rusqlite::Connection,
    session_id: &str,
) -> Result<SessionUsage, String> {
    let mut usage = SessionUsage::default();
    let mut assets = conn
        .prepare(
            "SELECT a.id,a.size FROM attachment_references r
             JOIN attachment_assets a ON a.id=r.asset_id WHERE r.session_id=?1
             GROUP BY a.id,a.size",
        )
        .map_err(|e| e.to_string())?;
    let asset_rows = assets
        .query_map([session_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })
        .map_err(|e| e.to_string())?;
    for row in asset_rows {
        let (id, size) = row.map_err(|e| e.to_string())?;
        if usage.asset_ids.insert(id) {
            usage.files += 1;
            usage.bytes = usage.bytes.saturating_add(size.max(0) as u64);
        }
    }
    drop(assets);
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
        let raw: String = row.map_err(|e| e.to_string())?;
        let list: Vec<AttachmentMeta> = serde_json::from_str(&raw).unwrap_or_default();
        for meta in list {
            if meta.asset_id.is_some() {
                continue;
            }
            if usage.paths.insert(meta.path.clone()) {
                usage.files += 1;
                usage.bytes = usage.bytes.saturating_add(meta.size);
            }
        }
    }
    Ok(usage)
}

/// 纯校验：身份可以是新资产 id 或历史路径；同身份复用不增加用量。
pub(crate) fn quota_violation(
    usage: &SessionUsage,
    identity: Option<&str>,
    size: u64,
    quota: AttachmentQuota,
) -> Option<String> {
    if let Some(id) = identity
        && (usage.paths.contains(id) || usage.asset_ids.contains(id))
    {
        return None;
    }
    if usage.files + 1 > quota.max_files {
        return Some(format!(
            "本会话附件数量已达上限 {} 个,请先在附件中心清理",
            quota.max_files
        ));
    }
    if usage.bytes.saturating_add(size) > quota.max_bytes {
        return Some(format!(
            "本会话附件容量将超过上限 {}MB(已用 {:.1}MB),请先在附件中心清理",
            quota.max_mb(),
            usage.bytes as f64 / (1024.0 * 1024.0)
        ));
    }
    None
}

/// 资产引用配额：同一资产在同会话的任意数量引用只计一次。
pub(crate) fn check_asset_quota_on(
    conn: &rusqlite::Connection,
    session_id: &str,
    asset_id: &str,
    size: u64,
) -> Result<(), String> {
    if size > MAX_ATTACHMENT_SESSION_MAX_MB as u64 * 1024 * 1024 {
        return Err("附件容量超出配额可表达范围".into());
    }
    let quota = current_quota();
    let usage = session_usage_on(conn, session_id)?;
    match quota_violation(&usage, Some(asset_id), size, quota) {
        Some(reason) => Err(reason),
        None => Ok(()),
    }
}

/// 读取设置中的当前配额(供前端展示与后端校验共用同一口径)。
pub(crate) fn current_quota() -> AttachmentQuota {
    crate::settings::attachment_quota()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::AttachmentQuota;

    fn setup_db() -> rusqlite::Connection {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::schema::migrate(&conn).unwrap();
        conn.execute(
            "INSERT INTO sessions(id, title, created, updated) VALUES('s1','配额测试','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
        crate::db::branches::ensure_main_on(&conn, "s1").unwrap();
        conn
    }

    fn meta(path: &str, size: u64) -> AttachmentMeta {
        AttachmentMeta {
            name: path.rsplit('/').next().unwrap_or(path).to_string(),
            path: path.into(),
            kind: "text".into(),
            size,
            extracted_text: None,
            doc_id: None,
            chunk_count: None,
            summary: None,
            extract_note: None,
            asset_id: None,
            reference_id: None,
        }
    }

    fn add_msg(conn: &rusqlite::Connection, metas: &[AttachmentMeta]) {
        crate::db::messages::append_on(
            conn,
            "s1",
            "user",
            "附件消息",
            None,
            0,
            Some(&serde_json::to_string(metas).unwrap()),
            None,
            None,
            "main",
        )
        .unwrap();
    }

    #[test]
    fn usage_dedupes_same_path() {
        let conn = setup_db();
        let same = meta(r"D:\att\s1\a.png", 10);
        add_msg(&conn, std::slice::from_ref(&same));
        // 同路径再次复用:不应重复计数
        add_msg(&conn, &[same]);
        add_msg(&conn, &[meta(r"D:\att\s1\b.txt", 30)]);
        let usage = session_usage_on(&conn, "s1").unwrap();
        assert_eq!(usage.files, 2);
        assert_eq!(usage.bytes, 40);
        assert!(usage.paths.contains(r"D:\att\s1\a.png"));
        // 其他会话不串味
        add_msg(&conn, &[]);
        assert_eq!(session_usage_on(&conn, "s2").unwrap().files, 0);
    }

    #[test]
    fn violation_reports_count_and_capacity() {
        let mut usage = SessionUsage {
            files: 2,
            bytes: 3,
            ..Default::default()
        };
        usage.paths.insert(r"D:\att\s1\a.png".into());
        let quota = AttachmentQuota {
            max_files: 3,
            max_bytes: 8 * 1024 * 1024,
        };

        // 第三个文件放行;第四个被数量拦截
        assert!(quota_violation(&usage, None, 1, quota).is_none());
        usage.files = 3;
        let err = quota_violation(&usage, None, 1, quota).unwrap();
        assert!(err.contains("数量已达上限 3 个"), "{err}");

        // 同路径复用不占新名额
        assert!(quota_violation(&usage, Some(r"D:\att\s1\a.png"), 99, quota).is_none());

        // 容量超限(7MB + 2MB > 8MB)
        usage.files = 1;
        usage.bytes = 7 * 1024 * 1024;
        let err = quota_violation(&usage, None, 2 * 1024 * 1024, quota).unwrap();
        assert!(err.contains("容量将超过上限 8MB"), "{err}");
        assert!(quota_violation(&usage, None, 1024 * 1024, quota).is_none());
    }

    #[test]
    fn violation_tolerates_zero_quota_usage() {
        let quota = AttachmentQuota {
            max_files: 1,
            max_bytes: 1024,
        };
        let empty = SessionUsage::default();
        assert!(quota_violation(&empty, None, 512, quota).is_none());
    }

    #[test]
    fn usage_skips_malformed_attachments_json() {
        let conn = setup_db();
        // 历史坏数据(截断的 JSON)不应让用量统计整体报错
        crate::db::messages::append_on(
            &conn,
            "s1",
            "user",
            "坏数据",
            None,
            0,
            Some("[{\"name\":"),
            None,
            None,
            "main",
        )
        .unwrap();
        add_msg(&conn, &[meta(r"D:\att\s1\a.png", 10)]);
        let usage = session_usage_on(&conn, "s1").unwrap();
        assert_eq!(usage.files, 1);
        assert_eq!(usage.bytes, 10);
    }
}
