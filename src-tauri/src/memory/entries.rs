//! 统一记忆条目(v49):唯一事实源。
//!
//! 作用域 global / project / session;kind 决定渲染章节;status 区分
//! active / candidate / archived / rejected。写操作(见 `entries_write`)同事务留审计与
//! 条目级版本(见 `entries_meta`),`memory.md` 只作为渲染副本(见 `render.rs`)。
//!
//! 该模块不碰全局连接锁:调用方传入 `&Connection`,避免与 `db::conn()` 嵌套加锁死锁。

use chrono::Local;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

pub const SCOPES: [&str; 3] = ["global", "project", "session"];
pub const KINDS: [&str; 10] = [
    "summary",
    "fact",
    "preference",
    "decision",
    "term",
    "todo",
    "doc",
    "artifact",
    "material",
    "custom",
];
pub const STATUSES: [&str; 4] = ["active", "candidate", "archived", "rejected"];

/// 敏感信息片段(source != manual 时拒绝入库)。
const SECRET_MARKERS: [&str; 6] = [
    "sk-",
    "api_key",
    "apikey",
    "password=",
    "passwd=",
    "-----begin",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: i64,
    pub scope: String,
    pub owner_id: String,
    pub kind: String,
    pub title: String,
    pub content: String,
    pub source: String,
    pub status: String,
    pub pinned: bool,
    pub confidence: f64,
    pub dedupe_key: String,
    pub source_session: Option<String>,
    pub source_msg_id: Option<i64>,
    pub created: String,
    pub updated: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryInput {
    pub scope: String,
    #[serde(default)]
    pub owner_id: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub title: String,
    pub content: String,
    #[serde(default = "default_source")]
    pub source: String,
    /// 缺省:会话直接生效;项目/全局进候选(由调用方按设置显式指定)。
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default = "default_confidence")]
    pub confidence: f64,
    #[serde(default)]
    pub source_session: Option<String>,
    #[serde(default)]
    pub source_msg_id: Option<i64>,
}

fn default_kind() -> String {
    "fact".into()
}
fn default_source() -> String {
    "manual".into()
}
fn default_confidence() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryPatch {
    pub id: i64,
    pub title: Option<String>,
    pub content: Option<String>,
    pub kind: Option<String>,
    pub pinned: Option<bool>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Relation {
    pub id: i64,
    pub scope: String,
    pub owner_id: String,
    pub from_title: String,
    pub to_title: String,
    pub relation_type: String,
    pub source: String,
    pub created: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryVersion {
    pub id: i64,
    pub entry_id: i64,
    pub title: String,
    pub content: String,
    pub note: String,
    pub created: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditRow {
    pub id: i64,
    pub action: String,
    pub scope: String,
    pub owner_id: String,
    pub entry_id: Option<i64>,
    pub detail: String,
    pub created: String,
}

/// 稳定去重键:FNV-1a(kind + title + content 归一化)。
pub fn dedupe_key(kind: &str, title: &str, content: &str) -> String {
    let norm = |s: &str| {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let raw = format!("{}\u{1}{}\u{1}{}", kind, norm(title), norm(content));
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in raw.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// 密钥/口令模式扫描(自动轨道一律拒绝)。
pub fn contains_secret(text: &str) -> bool {
    let lower = text.to_lowercase();
    SECRET_MARKERS.iter().any(|m| lower.contains(m))
}

pub(super) fn now() -> String {
    Local::now().to_rfc3339()
}

fn validate_scope(scope: &str) -> Result<(), String> {
    if SCOPES.contains(&scope) {
        Ok(())
    } else {
        Err(format!("非法记忆作用域: {scope}"))
    }
}

pub(super) fn validate_kind(kind: &str) -> Result<(), String> {
    if KINDS.contains(&kind) {
        Ok(())
    } else {
        Err(format!("非法记忆类型: {kind}"))
    }
}

pub(super) fn validate_status(status: &str) -> Result<(), String> {
    if STATUSES.contains(&status) {
        Ok(())
    } else {
        Err(format!("非法记忆状态: {status}"))
    }
}

/// 归属校验:global 必须空 owner;project/session 必须存在对应记录。
pub fn ensure_owner(conn: &Connection, scope: &str, owner_id: &str) -> Result<(), String> {
    validate_scope(scope)?;
    match scope {
        "global" => {
            if !owner_id.is_empty() {
                return Err("全局记忆不允许 owner_id".into());
            }
            Ok(())
        }
        "project" => {
            let exists: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM projects WHERE id=?1",
                    params![owner_id],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            if exists == 0 {
                return Err(format!("项目不存在: {owner_id}"));
            }
            Ok(())
        }
        _ => {
            let exists: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sessions WHERE id=?1",
                    params![owner_id],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            if exists == 0 {
                return Err(format!("会话不存在: {owner_id}"));
            }
            Ok(())
        }
    }
}

pub(super) const ENTRY_COLS: &str = "id, scope, owner_id, kind, title, content, source, status, \
     pinned, confidence, dedupe_key, source_session, source_msg_id, created, updated";

pub(super) fn row_to_entry(r: &rusqlite::Row<'_>) -> rusqlite::Result<Entry> {
    Ok(Entry {
        id: r.get(0)?,
        scope: r.get(1)?,
        owner_id: r.get(2)?,
        kind: r.get(3)?,
        title: r.get(4)?,
        content: r.get(5)?,
        source: r.get(6)?,
        status: r.get(7)?,
        pinned: r.get::<_, i64>(8)? != 0,
        confidence: r.get(9)?,
        dedupe_key: r.get(10)?,
        source_session: r.get(11)?,
        source_msg_id: r.get(12)?,
        created: r.get(13)?,
        updated: r.get(14)?,
    })
}

/// 读取后解密正文字段(未加密值原样返回;错密钥报错不静默)。
fn decode_entry(mut entry: Entry) -> Result<Entry, String> {
    entry.content = crate::field_crypt::reveal(&entry.content)?;
    Ok(entry)
}

pub fn get(conn: &Connection, id: i64) -> Result<Option<Entry>, String> {
    let row = conn
        .query_row(
            &format!("SELECT {ENTRY_COLS} FROM memory_entries WHERE id=?1"),
            params![id],
            row_to_entry,
        )
        .optional()
        .map_err(|e| e.to_string())?;
    row.map(decode_entry).transpose()
}

/// 列出条目。query 非空时按标题/正文模糊匹配;status=none 表示不过滤,
/// status=pending 表示 active + candidate(注入 / 检索口径)。
pub fn list(
    conn: &Connection,
    scope: Option<&str>,
    owner_id: Option<&str>,
    status: Option<&str>,
    query: Option<&str>,
) -> Result<Vec<Entry>, String> {
    let mut sql = format!("SELECT {ENTRY_COLS} FROM memory_entries WHERE 1=1");
    let mut args: Vec<String> = Vec::new();
    if let Some(s) = scope.filter(|s| !s.is_empty()) {
        validate_scope(s)?;
        args.push(s.to_string());
        sql.push_str(&format!(" AND scope=?{}", args.len()));
    }
    if let Some(o) = owner_id {
        args.push(o.to_string());
        sql.push_str(&format!(" AND owner_id=?{}", args.len()));
    }
    if let Some(st) = status.filter(|s| !s.is_empty() && *s != "none") {
        if st == "pending" {
            sql.push_str(" AND status IN ('candidate','active')");
        } else {
            validate_status(st)?;
            args.push(st.to_string());
            sql.push_str(&format!(" AND status=?{}", args.len()));
        }
    }
    // 加密开启时正文已不是明文,SQL LIKE 会全部落空:改为读取后内存过滤,
    // 保证开启加密不牺牲记忆检索。
    let needle = query
        .filter(|q| !q.trim().is_empty())
        .map(|q| q.trim().to_lowercase());
    let encrypted = crate::field_crypt::enabled();
    if let Some(q) = needle.as_ref().filter(|_| !encrypted) {
        args.push(format!("%{q}%"));
        let idx = args.len();
        sql.push_str(&format!(" AND (title LIKE ?{idx} OR content LIKE ?{idx})"));
    }
    sql.push_str(" ORDER BY pinned DESC, status='candidate' DESC, kind, updated DESC, id DESC");
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let collected = stmt
        .query_map(rusqlite::params_from_iter(args), row_to_entry)
        .map_err(|e| e.to_string())?;
    let mut rows: Vec<Entry> = collected
        .collect::<rusqlite::Result<_>>()
        .map_err(|e| e.to_string())?;
    drop(stmt);
    for row in &mut rows {
        row.content = crate::field_crypt::reveal(&row.content)?;
    }
    if let Some(q) = needle.as_ref().filter(|_| encrypted) {
        rows.retain(|e| e.title.to_lowercase().contains(q) || e.content.to_lowercase().contains(q));
    }
    Ok(rows)
}

// 写入与元数据分别拆到子模块,对外 API 保持 `entries::xxx` 不变。
pub use super::entries_meta::{
    CANDIDATE_TTL_DAYS, audit, delete_relation, expire_candidates, list_audit, list_relations,
    list_versions, purge_scope, rollback_version, stats, upsert_relation,
};
pub use super::entries_write::{clear_scope, create, delete, promote, set_status, update, upsert};
pub use super::similar::{SIMILAR_MIN_SCORE, SimilarPair, similar};
