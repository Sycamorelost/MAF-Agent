//! 条目写入:创建 / 幂等 upsert / 更新 / 状态 / 提升 / 删除 / 清空。
//!
//! 从 `entries.rs` 拆出;审计与版本快照在 `entries_meta.rs`。

use rusqlite::{Connection, params};

use super::entries::{
    Entry, EntryInput, EntryPatch, contains_secret, dedupe_key, ensure_owner, get, now,
    validate_kind, validate_status,
};
use super::entries_meta::{audit, snapshot_version};

/// 新建条目:校验 → 敏感信息拦截 → 插入 → 审计。
pub fn create(conn: &Connection, input: EntryInput) -> Result<Entry, String> {
    let content = input.content.trim();
    if content.is_empty() {
        return Err("记忆正文不能为空".into());
    }
    validate_kind(&input.kind)?;
    ensure_owner(conn, &input.scope, &input.owner_id)?;
    if input.source != "manual" && contains_secret(content) {
        return Err("疑似密钥/口令内容,已拒绝写入记忆".into());
    }
    let status = input.status.clone().unwrap_or_else(|| {
        if input.scope == "session" {
            "active".into()
        } else {
            "candidate".into()
        }
    });
    validate_status(&status)?;
    let key = dedupe_key(&input.kind, &input.title, content);
    let ts = now();
    // W2.5:开关关闭时原样写入;开启时落盘为 `enc:` 密文。
    let stored = crate::field_crypt::protect(content)?;
    conn.execute(
        "INSERT INTO memory_entries(scope, owner_id, kind, title, content, source, status, \
         pinned, confidence, dedupe_key, source_session, source_msg_id, created, updated) \
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?13)",
        params![
            input.scope,
            input.owner_id,
            input.kind,
            input.title.trim(),
            stored,
            input.source,
            status,
            input.pinned as i64,
            input.confidence,
            key,
            input.source_session,
            input.source_msg_id,
            ts
        ],
    )
    .map_err(|e| format!("写入记忆失败: {e}"))?;
    let id = conn.last_insert_rowid();
    let entry = get(conn, id)?.ok_or("记忆写入后读取失败")?;
    audit(
        conn,
        "create",
        &entry.scope,
        &entry.owner_id,
        Some(id),
        &format!("{} · {}", entry.kind, entry.title),
    )?;
    Ok(entry)
}

/// 按 dedupe_key 幂等写入:已存在则更新正文/状态(仅当确有变化),返回 (条目, 是否新建)。
pub fn upsert(conn: &Connection, input: EntryInput) -> Result<(Entry, bool), String> {
    let key = dedupe_key(&input.kind, &input.title, input.content.trim());
    let existing: Option<Entry> = conn
        .query_row(
            &format!(
                "SELECT {} FROM memory_entries WHERE scope=?1 AND owner_id=?2 AND dedupe_key=?3",
                super::entries::ENTRY_COLS
            ),
            params![input.scope, input.owner_id, key],
            super::entries::row_to_entry,
        )
        .ok();
    if let Some(mut e) = existing {
        let patch = EntryPatch {
            id: e.id,
            title: Some(input.title.clone()),
            content: Some(input.content.clone()),
            kind: None,
            pinned: if input.pinned { Some(true) } else { None },
            status: input.status.clone(),
        };
        e = update(conn, patch, "upsert")?;
        return Ok((e, false));
    }
    let entry = create(conn, input)?;
    Ok((entry, true))
}

/// 更新条目:先快照旧版 → 更新 → 审计。
pub fn update(conn: &Connection, patch: EntryPatch, note: &str) -> Result<Entry, String> {
    let old = get(conn, patch.id)?.ok_or_else(|| format!("记忆不存在: {}", patch.id))?;
    let mut entry = old.clone();
    if let Some(t) = patch.title {
        entry.title = t;
    }
    if let Some(c) = patch.content {
        let c = c.trim().to_string();
        if c.is_empty() {
            return Err("记忆正文不能为空".into());
        }
        if entry.source != "manual" && contains_secret(&c) {
            return Err("疑似密钥/口令内容,已拒绝写入记忆".into());
        }
        entry.content = c;
    }
    if let Some(k) = patch.kind {
        validate_kind(&k)?;
        entry.kind = k;
    }
    if let Some(p) = patch.pinned {
        entry.pinned = p;
    }
    if let Some(s) = patch.status {
        validate_status(&s)?;
        entry.status = s;
    }
    entry.dedupe_key = dedupe_key(&entry.kind, &entry.title, &entry.content);
    if old.title == entry.title
        && old.content == entry.content
        && old.kind == entry.kind
        && old.pinned == entry.pinned
        && old.status == entry.status
    {
        return Ok(old);
    }
    snapshot_version(conn, &old, note)?;
    let stored = crate::field_crypt::protect(&entry.content)?;
    conn.execute(
        "UPDATE memory_entries SET kind=?1, title=?2, content=?3, status=?4, pinned=?5, \
         dedupe_key=?6, updated=?7 WHERE id=?8",
        params![
            entry.kind,
            entry.title,
            stored,
            entry.status,
            entry.pinned as i64,
            entry.dedupe_key,
            now(),
            entry.id
        ],
    )
    .map_err(|e| format!("更新记忆失败: {e}"))?;
    audit(
        conn,
        "update",
        &entry.scope,
        &entry.owner_id,
        Some(entry.id),
        note,
    )?;
    get(conn, entry.id)?.ok_or_else(|| "记忆更新后读取失败".to_string())
}

/// 状态流转(接受候选 / 拒绝 / 归档 / 恢复)。
pub fn set_status(conn: &Connection, id: i64, status: &str) -> Result<Entry, String> {
    validate_status(status)?;
    update(
        conn,
        EntryPatch {
            id,
            title: None,
            content: None,
            kind: None,
            pinned: None,
            status: Some(status.to_string()),
        },
        status,
    )
}

/// 提升:会话 → 项目 → 全局,保留来源会话并重置为 active。
pub fn promote(conn: &Connection, id: i64, scope: &str, owner_id: &str) -> Result<Entry, String> {
    let old = get(conn, id)?.ok_or_else(|| format!("记忆不存在: {id}"))?;
    ensure_owner(conn, scope, owner_id)?;
    let key = dedupe_key(&old.kind, &old.title, &old.content);
    let ts = now();
    let stored = crate::field_crypt::protect(&old.content)?;
    conn.execute(
        "INSERT INTO memory_entries(scope, owner_id, kind, title, content, source, status, \
         pinned, confidence, dedupe_key, source_session, source_msg_id, created, updated) \
         VALUES(?1,?2,?3,?4,?5,'promote','active',?6,?7,?8,?9,?10,?11,?11)",
        params![
            scope,
            owner_id,
            old.kind,
            old.title,
            stored,
            old.pinned as i64,
            old.confidence,
            key,
            old.source_session.or(Some(old.owner_id.clone())),
            old.source_msg_id,
            ts
        ],
    )
    .map_err(|e| format!("提升记忆失败: {e}"))?;
    let new_id = conn.last_insert_rowid();
    audit(
        conn,
        "promote",
        scope,
        owner_id,
        Some(new_id),
        &format!("from {}:{}", old.scope, old.id),
    )?;
    get(conn, new_id)?.ok_or_else(|| "提升后读取失败".to_string())
}

/// 删除条目(连带版本),留审计。
pub fn delete(conn: &Connection, id: i64) -> Result<(), String> {
    let old = get(conn, id)?.ok_or_else(|| format!("记忆不存在: {id}"))?;
    conn.execute(
        "DELETE FROM memory_entry_versions WHERE entry_id=?1",
        params![id],
    )
    .map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM memory_entries WHERE id=?1", params![id])
        .map_err(|e| e.to_string())?;
    audit(
        conn,
        "delete",
        &old.scope,
        &old.owner_id,
        Some(id),
        &format!("{} · {}", old.kind, old.title),
    )
}

/// 清空某个作用域(global / project / session)。
pub fn clear_scope(conn: &Connection, scope: &str, owner_id: &str) -> Result<usize, String> {
    if !super::entries::SCOPES.contains(&scope) {
        return Err(format!("非法记忆作用域: {scope}"));
    }
    let ids: Vec<i64> = {
        let mut stmt = conn
            .prepare("SELECT id FROM memory_entries WHERE scope=?1 AND owner_id=?2")
            .map_err(|e| e.to_string())?;
        stmt.query_map(params![scope, owner_id], |r| r.get(0))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect()
    };
    for id in &ids {
        conn.execute(
            "DELETE FROM memory_entry_versions WHERE entry_id=?1",
            params![id],
        )
        .map_err(|e| e.to_string())?;
    }
    conn.execute(
        "DELETE FROM memory_entries WHERE scope=?1 AND owner_id=?2",
        params![scope, owner_id],
    )
    .map_err(|e| e.to_string())?;
    audit(
        conn,
        "clear",
        scope,
        owner_id,
        None,
        &format!("deleted {}", ids.len()),
    )?;
    Ok(ids.len())
}
