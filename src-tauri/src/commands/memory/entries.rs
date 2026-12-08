//! 统一记忆中心 IPC:条目 CRUD、候选、提升、关系、版本、注入预览、导入导出。
//!
//! 所有写操作完成后:重建渲染副本(memory.md / 项目 / 全局)→ 广播
//! `memory_entries_changed`,前端据此刷新列表与注入预览。

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::memory::{self, compose::ComposeResult, entries, render};

fn with_conn<T>(f: impl FnOnce(&rusqlite::Connection) -> Result<T, String>) -> Result<T, String> {
    let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
    f(&conn)
}

/// 写操作收尾:重建渲染副本 + 广播变更(渲染失败只告警,不回滚条目)。
fn after_change(app: &AppHandle, scope: &str, owner_id: &str) {
    if let Err(e) = memory::render_scope(scope, owner_id) {
        log::warn!("[memory] 重建 {scope}:{owner_id} 渲染副本失败: {e}");
    }
    crate::diagnostics::safe_emit(
        app,
        "memory_entries_changed",
        serde_json::json!({ "scope": scope, "owner_id": owner_id }),
    );
}

#[tauri::command]
pub async fn memory_entries_list(
    scope: Option<String>,
    owner_id: Option<String>,
    status: Option<String>,
    query: Option<String>,
) -> Result<Vec<entries::Entry>, String> {
    with_conn(|c| {
        entries::list(
            c,
            scope.as_deref(),
            owner_id.as_deref(),
            status.as_deref(),
            query.as_deref(),
        )
    })
}

#[tauri::command]
pub async fn memory_entry_create(
    input: entries::EntryInput,
    app: AppHandle,
) -> Result<entries::Entry, String> {
    let entry = with_conn(|c| entries::create(c, input))?;
    after_change(&app, &entry.scope, &entry.owner_id);
    Ok(entry)
}

#[tauri::command]
pub async fn memory_entry_upsert(
    input: entries::EntryInput,
    app: AppHandle,
) -> Result<entries::Entry, String> {
    let entry = with_conn(|c| entries::upsert(c, input).map(|(e, _)| e))?;
    after_change(&app, &entry.scope, &entry.owner_id);
    Ok(entry)
}

#[tauri::command]
pub async fn memory_entry_update(
    patch: entries::EntryPatch,
    app: AppHandle,
) -> Result<entries::Entry, String> {
    let entry = with_conn(|c| entries::update(c, patch, "manual"))?;
    after_change(&app, &entry.scope, &entry.owner_id);
    Ok(entry)
}

#[tauri::command]
pub async fn memory_entry_delete(id: i64, app: AppHandle) -> Result<(), String> {
    let entry = with_conn(|c| entries::get(c, id))?.ok_or_else(|| format!("记忆不存在: {id}"))?;
    with_conn(|c| entries::delete(c, id))?;
    after_change(&app, &entry.scope, &entry.owner_id);
    Ok(())
}

#[tauri::command]
pub async fn memory_entry_set_status(
    id: i64,
    status: String,
    app: AppHandle,
) -> Result<entries::Entry, String> {
    let entry = with_conn(|c| entries::set_status(c, id, &status))?;
    after_change(&app, &entry.scope, &entry.owner_id);
    Ok(entry)
}

#[tauri::command]
pub async fn memory_entry_promote(
    id: i64,
    scope: String,
    owner_id: String,
    app: AppHandle,
) -> Result<entries::Entry, String> {
    let entry = with_conn(|c| entries::promote(c, id, &scope, &owner_id))?;
    after_change(&app, &entry.scope, &entry.owner_id);
    Ok(entry)
}

#[tauri::command]
pub async fn memory_entry_versions(entry_id: i64) -> Result<Vec<entries::EntryVersion>, String> {
    with_conn(|c| entries::list_versions(c, entry_id))
}

/// 相似条目提示:同作用域 + 同 kind + 高重合,只提示不自动合并。
#[tauri::command]
pub async fn memory_similar(
    scope: String,
    owner_id: String,
    limit: Option<usize>,
) -> Result<Vec<entries::SimilarPair>, String> {
    with_conn(|c| {
        entries::similar(
            c,
            &scope,
            &owner_id,
            entries::SIMILAR_MIN_SCORE,
            limit.unwrap_or(20),
        )
    })
}

#[tauri::command]
pub async fn memory_entry_rollback(
    version_id: i64,
    app: AppHandle,
) -> Result<entries::Entry, String> {
    let entry = with_conn(|c| entries::rollback_version(c, version_id))?;
    after_change(&app, &entry.scope, &entry.owner_id);
    Ok(entry)
}

// ---------------- 关系 ----------------

#[tauri::command]
pub async fn memory_relations_list(
    scope: Option<String>,
    owner_id: Option<String>,
) -> Result<Vec<entries::Relation>, String> {
    with_conn(|c| entries::list_relations(c, scope.as_deref(), owner_id.as_deref()))
}

#[tauri::command]
pub async fn memory_relation_upsert(
    scope: String,
    owner_id: String,
    from_title: String,
    to_title: String,
    relation_type: Option<String>,
    app: AppHandle,
) -> Result<(), String> {
    with_conn(|c| {
        entries::upsert_relation(
            c,
            &scope,
            &owner_id,
            &from_title,
            &to_title,
            relation_type.as_deref().unwrap_or("related_to"),
            "manual",
        )
    })?;
    crate::diagnostics::safe_emit(
        &app,
        "memory_entries_changed",
        serde_json::json!({ "scope": scope, "owner_id": owner_id }),
    );
    Ok(())
}

#[tauri::command]
pub async fn memory_relation_delete(id: i64, app: AppHandle) -> Result<(), String> {
    with_conn(|c| entries::delete_relation(c, id))?;
    crate::diagnostics::safe_emit(&app, "memory_entries_changed", serde_json::json!({}));
    Ok(())
}

// ---------------- 注入 / 统计 / 渲染 ----------------

/// 三层记忆注入(后端唯一实现)。前端发送前调用,memory 中心注入预览同源。
#[tauri::command]
pub async fn memory_compose(
    session_id: String,
    strategy: Option<String>,
) -> Result<ComposeResult, String> {
    memory::validate_id(&session_id)?;
    with_conn(|c| memory::compose::compose(c, &session_id, strategy.as_deref().unwrap_or("hybrid")))
}

#[derive(Debug, Serialize)]
pub struct MemoryStats {
    pub total: i64,
    pub candidates: i64,
}

#[tauri::command]
pub async fn memory_stats(session_id: String) -> Result<MemoryStats, String> {
    memory::validate_id(&session_id)?;
    let (total, candidates) = with_conn(|c| entries::stats(c, &session_id))?;
    Ok(MemoryStats { total, candidates })
}

/// 渲染某个作用域的正文(注入预览 / 只读查看)。
#[tauri::command]
pub async fn memory_scope_text(scope: String, owner_id: String) -> Result<String, String> {
    with_conn(|c| render::render_body(c, &scope, &owner_id))
}

#[tauri::command]
pub async fn memory_render_scope(scope: String, owner_id: String) -> Result<String, String> {
    with_conn(|c| {
        render::write_scope(c, &scope, &owner_id).map(|p| p.to_string_lossy().into_owned())
    })
}

#[tauri::command]
pub async fn memory_clear_scope(
    scope: String,
    owner_id: String,
    app: AppHandle,
) -> Result<usize, String> {
    let n = with_conn(|c| entries::clear_scope(c, &scope, &owner_id))?;
    after_change(&app, &scope, &owner_id);
    Ok(n)
}

#[tauri::command]
pub async fn memory_audit_list(limit: Option<i64>) -> Result<Vec<entries::AuditRow>, String> {
    with_conn(|c| entries::list_audit(c, limit.unwrap_or(100)))
}

/// 候选自动过期:默认 30 天未确认即标记为 rejected(软过期,可审计)。
#[tauri::command]
pub async fn memory_expire_candidates(days: Option<i64>, app: AppHandle) -> Result<usize, String> {
    let keep = days.unwrap_or(entries::CANDIDATE_TTL_DAYS);
    let n = with_conn(|c| entries::expire_candidates(c, keep))?;
    if n > 0 {
        crate::diagnostics::safe_emit(
            &app,
            "memory_entries_changed",
            serde_json::json!({ "expired": n }),
        );
    }
    Ok(n)
}

// ---------------- 导出 / 导入 ----------------

#[derive(Debug, Serialize, Deserialize)]
pub struct MemoryBundle {
    pub version: u32,
    pub scope: String,
    pub owner_id: String,
    pub entries: Vec<entries::Entry>,
    pub relations: Vec<entries::Relation>,
}

#[tauri::command]
pub async fn memory_export(scope: String, owner_id: String) -> Result<MemoryBundle, String> {
    with_conn(|c| {
        Ok(MemoryBundle {
            version: 1,
            scope: scope.clone(),
            owner_id: owner_id.clone(),
            entries: entries::list(c, Some(&scope), Some(&owner_id), None, None)?,
            relations: entries::list_relations(c, Some(&scope), Some(&owner_id))?,
        })
    })
}

/// 导入:merge=true 按 dedupe_key 合并;false 先清空目标作用域再导入。
#[tauri::command]
pub async fn memory_import(
    scope: String,
    owner_id: String,
    bundle: MemoryBundle,
    merge: bool,
    app: AppHandle,
) -> Result<usize, String> {
    let count = with_conn(|c| {
        if !merge {
            entries::clear_scope(c, &scope, &owner_id)?;
        }
        let mut n = 0usize;
        for e in &bundle.entries {
            let input = entries::EntryInput {
                scope: scope.clone(),
                owner_id: owner_id.clone(),
                kind: e.kind.clone(),
                title: e.title.clone(),
                content: e.content.clone(),
                source: "import".into(),
                status: Some(e.status.clone()),
                pinned: e.pinned,
                confidence: e.confidence,
                source_session: e.source_session.clone(),
                source_msg_id: e.source_msg_id,
            };
            entries::upsert(c, input)?;
            n += 1;
        }
        for r in &bundle.relations {
            entries::upsert_relation(
                c,
                &scope,
                &owner_id,
                &r.from_title,
                &r.to_title,
                &r.relation_type,
                "import",
            )?;
        }
        Ok(n)
    })?;
    after_change(&app, &scope, &owner_id);
    Ok(count)
}

// ---------------- 设置 ----------------

#[tauri::command]
pub async fn memory_settings_get() -> Result<memory::settings::MemorySettings, String> {
    Ok(memory::settings::load())
}

#[tauri::command]
pub async fn memory_settings_save(
    settings: memory::settings::MemorySettings,
) -> Result<(), String> {
    memory::settings::save(&settings)
}
