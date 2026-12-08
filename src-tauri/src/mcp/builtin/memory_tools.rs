//! 内置记忆 MCP 工具执行:直接读写统一条目表(`memory_entries`)。
//!
//! 与外部 `server-memory` 不同,这里没有独立事实源:
//!   - 查询默认覆盖 会话 + 项目 + 全局 三层;
//!   - 写入按设置落到 active 或 candidate;
//!   - 删除/清空工具走审批(见 `WRITE_TOOL_NAMES`),查询免审。

use serde_json::{Value, json};

use crate::memory::{entries, settings};

pub(crate) fn handles(name: &str) -> bool {
    matches!(
        name,
        "memory_search"
            | "memory_list"
            | "memory_upsert"
            | "memory_delete"
            | "memory_relation_upsert"
            | "memory_promote"
    )
}

fn project_of(conn: &rusqlite::Connection, session_id: &str) -> Option<String> {
    conn.query_row(
        "SELECT project_id FROM sessions WHERE id=?1",
        rusqlite::params![session_id],
        |r| r.get(0),
    )
    .ok()
    .flatten()
    .filter(|p: &String| !p.is_empty())
}

/// 解析目标 (scope, owner)。缺省 = 会话;project 未显式给 owner 时取会话所属项目。
fn resolve_scope(
    conn: &rusqlite::Connection,
    args: &Value,
    session_id: Option<&str>,
) -> Result<(String, String), String> {
    let scope = args
        .get("scope")
        .and_then(|v| v.as_str())
        .unwrap_or("session");
    match scope {
        "global" => Ok(("global".into(), String::new())),
        "project" => {
            let owner = args
                .get("owner_id")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .or_else(|| session_id.and_then(|s| project_of(conn, s)))
                .ok_or("项目记忆需要 owner_id 或会话已归属项目")?;
            Ok(("project".into(), owner))
        }
        "session" => {
            let owner = session_id
                .map(str::to_string)
                .or_else(|| {
                    args.get("owner_id")
                        .and_then(|v| v.as_str())
                        .map(str::to_string)
                })
                .ok_or("会话记忆需要 session 上下文")?;
            Ok(("session".into(), owner))
        }
        other => Err(format!("非法 scope: {other}")),
    }
}

fn entry_json(e: &entries::Entry) -> Value {
    json!({
        "id": e.id,
        "scope": e.scope,
        "kind": e.kind,
        "title": e.title,
        "content": e.content,
        "status": e.status,
        "pinned": e.pinned,
        "source": e.source,
        "updated": e.updated,
    })
}

/// 收集可见作用域:会话 → 项目 → 全局(去重)。
fn visible_scopes(conn: &rusqlite::Connection, session_id: Option<&str>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    if let Some(sid) = session_id {
        out.push(("session".into(), sid.to_string()));
        if let Some(pid) = project_of(conn, sid) {
            out.push(("project".into(), pid));
        }
    }
    out.push(("global".into(), String::new()));
    out
}

pub(crate) fn exec(name: &str, args: &Value, session_id: Option<&str>) -> (String, bool) {
    // 启动早期/测试环境可能还没初始化数据库:直接返回可读错误,不能让 conn() panic。
    if !crate::db::is_initialized() {
        return ("记忆库尚未初始化".into(), false);
    }
    let Ok(conn) = crate::db::conn().lock() else {
        return ("记忆库繁忙,请稍后重试".into(), false);
    };
    let limit = args
        .get("limit")
        .and_then(|v| v.as_u64())
        .unwrap_or(20)
        .clamp(1, 100) as usize;
    match name {
        "memory_search" | "memory_list" => {
            let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
            let scopes: Vec<(String, String)> = match args.get("scope").and_then(|v| v.as_str()) {
                Some(s) if !s.is_empty() => match resolve_scope(&conn, args, session_id) {
                    Ok(pair) => vec![pair],
                    Err(e) => return (e, false),
                },
                _ => visible_scopes(&conn, session_id),
            };
            let q = if name == "memory_search" { query } else { "" };
            let mut out = Vec::new();
            for (scope, owner) in scopes {
                match entries::list(&conn, Some(&scope), Some(&owner), Some("pending"), Some(q)) {
                    Ok(list) => out.extend(list.into_iter().map(|e| entry_json(&e))),
                    Err(e) => return (e, false),
                }
                if out.len() >= limit {
                    break;
                }
            }
            out.truncate(limit);
            (
                serde_json::to_string_pretty(&json!({ "count": out.len(), "entries": out }))
                    .unwrap_or_else(|_| "[]".into()),
                true,
            )
        }
        "memory_upsert" => {
            let cfg = settings::load();
            if cfg.mcp_write == "readonly" {
                return (
                    "记忆写入策略为只读,已拒绝写入(可在设置 → 记忆中放开)".into(),
                    false,
                );
            }
            let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            if content.trim().is_empty() {
                return ("content 不能为空".into(), false);
            }
            let (scope, owner) = match resolve_scope(&conn, args, session_id) {
                Ok(p) => p,
                Err(e) => return (e, false),
            };
            let direct = if cfg.mcp_write == "direct" {
                true
            } else {
                scope == "session"
            };
            let input = entries::EntryInput {
                scope: scope.clone(),
                owner_id: owner.clone(),
                kind: args
                    .get("kind")
                    .and_then(|v| v.as_str())
                    .unwrap_or("fact")
                    .to_string(),
                title: args
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                content: content.to_string(),
                source: "mcp".into(),
                status: Some(if direct { "active" } else { "candidate" }.into()),
                pinned: args
                    .get("pinned")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                confidence: 0.9,
                source_session: session_id.map(str::to_string),
                source_msg_id: None,
            };
            match entries::upsert(&conn, input) {
                Ok((e, created)) => {
                    drop(conn);
                    let _ = crate::memory::render_scope(&scope, &owner);
                    (
                        serde_json::to_string_pretty(&json!({
                            "ok": true, "created": created, "entry": entry_json(&e)
                        }))
                        .unwrap_or_default(),
                        true,
                    )
                }
                Err(e) => (e, false),
            }
        }
        "memory_delete" => {
            let id = args.get("id").and_then(|v| v.as_i64());
            let Some(id) = id else {
                return ("缺少 id".into(), false);
            };
            let entry = match entries::get(&conn, id) {
                Ok(Some(e)) => e,
                Ok(None) => return (format!("记忆不存在: {id}"), false),
                Err(e) => return (e, false),
            };
            match entries::delete(&conn, id) {
                Ok(()) => {
                    drop(conn);
                    let _ = crate::memory::render_scope(&entry.scope, &entry.owner_id);
                    (format!("已删除记忆 {id}"), true)
                }
                Err(e) => (e, false),
            }
        }
        "memory_relation_upsert" => {
            let from = args.get("from").and_then(|v| v.as_str()).unwrap_or("");
            let to = args.get("to").and_then(|v| v.as_str()).unwrap_or("");
            let (scope, owner) = match resolve_scope(&conn, args, session_id) {
                Ok(p) => p,
                Err(e) => return (e, false),
            };
            let relation = args
                .get("relation_type")
                .and_then(|v| v.as_str())
                .unwrap_or("related_to");
            match entries::upsert_relation(&conn, &scope, &owner, from, to, relation, "mcp") {
                Ok(()) => (format!("已写入关系 {from} -> {to} ({relation})"), true),
                Err(e) => (e, false),
            }
        }
        "memory_promote" => {
            let Some(id) = args.get("id").and_then(|v| v.as_i64()) else {
                return ("缺少 id".into(), false);
            };
            let (scope, owner) = match resolve_scope(&conn, args, session_id) {
                Ok(p) => p,
                Err(e) => return (e, false),
            };
            match entries::promote(&conn, id, &scope, &owner) {
                Ok(e) => {
                    drop(conn);
                    let _ = crate::memory::render_scope(&scope, &owner);
                    (
                        format!("已提升为 {}:{} (id={})", e.scope, e.owner_id, e.id),
                        true,
                    )
                }
                Err(e) => (e, false),
            }
        }
        _ => ("未知记忆工具".into(), false),
    }
}
