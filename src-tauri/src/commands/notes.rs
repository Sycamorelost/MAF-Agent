//! 知识库 / 笔记库命令(迭代 D8)。
//!
//! 定位见 plan/05 §12:知识库 = 用户自建 Markdown 笔记 + FTS5 全文检索,
//! 与 memory.md 并列的第二种「文件即事实源」。
//!   - 落盘:`<repo>/data/notes/{8位hex}.md`,YAML front-matter + Markdown 正文
//!   - 索引:`notes` 元数据表 + `notes_fts`(trigram 分词,与 messages_fts 同口径)
//!   - 外部编辑 md 后,notes_list / notes_get 重新读盘即生效(文件为准)

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::db;
use crate::memory::new_session_id;

#[path = "notes_format.rs"]
mod notes_format;
pub(crate) use notes_format::{excerpt_of, notes_dir, parse_note, render_note, tags_to_db};

/// 笔记元数据(列表项,不含正文)。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NoteMeta {
    pub id: String,
    pub title: String,
    pub tags: Vec<String>,
    pub created: String,
    pub updated: String,
    /// 正文摘要(列表预览,前 120 字符)
    pub excerpt: String,
}

/// 笔记完整内容(notes_get 返回)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteDoc {
    pub id: String,
    pub title: String,
    pub tags: Vec<String>,
    pub created: String,
    pub updated: String,
    pub body: String,
    pub path: String,
}

/// 笔记文件的 YAML front-matter。
/// pub(crate):预置知识库种子(notes_presets)落盘时复用同一序列化格式。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct NoteFrontmatter {
    #[serde(default)]
    pub(crate) id: String,
    #[serde(default)]
    pub(crate) title: String,
    #[serde(default)]
    pub(crate) tags: Vec<String>,
    #[serde(default)]
    pub(crate) created: String,
    #[serde(default)]
    pub(crate) updated: String,
}

/// 按 id 写入/更新 DB 元数据 + 刷新 FTS(幂等 upsert,rid 稳定)。
pub(crate) fn index_note(
    id: &str,
    title: &str,
    tags: &str,
    path: &str,
    created: &str,
    updated: &str,
    body: &str,
) -> Result<(), String> {
    let conn = db::conn().lock().map_err(|e| e.to_string())?;
    // M-13:元数据 upsert 与 FTS 刷新同事务,避免 rid 查询后索引半成品
    // unchecked_transaction:全局 db Mutex 保证同一连接无并发使用
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO notes(id, title, tags, path, created, updated, body)
         VALUES(?1,?2,?3,?4,?5,?6,?7)
         ON CONFLICT(id) DO UPDATE SET
           title=excluded.title, tags=excluded.tags, path=excluded.path,
           updated=excluded.updated, body=excluded.body",
        params![id, title, tags, path, created, updated, body],
    )
    .map_err(|e| e.to_string())?;
    let rid: i64 = tx
        .query_row("SELECT rid FROM notes WHERE id=?1", [id], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    let content = format!("{title}\n{body}");
    if let Err(e) = tx.execute("DELETE FROM notes_fts WHERE rowid=?1", [rid]) {
        log::warn!("notes_fts 旧索引删除失败(rid={rid}): {e}");
    }
    if let Err(e) = tx.execute(
        "INSERT INTO notes_fts(rowid, content) VALUES(?1,?2)",
        params![rid, content],
    ) {
        log::warn!("notes_fts 索引失败(rid={rid}): {e}");
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

/// 从文件路径读取一条笔记(外部编辑即时生效);文件缺失返回 None。
fn read_note_file(path: &Path) -> Option<(NoteFrontmatter, String)> {
    let raw = fs::read_to_string(path).ok()?;
    Some(parse_note(&raw))
}

/// 列出全部笔记(扫盘 + 重建索引,返回按更新时间倒序的元数据)。
#[tauri::command]
pub async fn notes_list() -> Result<Vec<NoteMeta>, String> {
    let dir = notes_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("mkdir {} failed: {e}", dir.display()))?;

    let mut metas: Vec<NoteMeta> = Vec::new();
    let mut found: HashSet<String> = HashSet::new();

    let entries = fs::read_dir(&dir).map_err(|e| e.to_string())?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("md") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some((fm, body)) = read_note_file(&path) else {
            continue;
        };
        let id = if fm.id.trim().is_empty() {
            stem.to_string()
        } else {
            fm.id.clone()
        };
        let title = if fm.title.trim().is_empty() {
            // 无标题时用正文首个非空行兜底
            body.lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .trim()
                .trim_start_matches('#')
                .trim()
                .to_string()
        } else {
            fm.title.clone()
        };
        let created = fm.created.clone();
        let updated = fm.updated.clone();
        let path_str = path.to_string_lossy().to_string();
        let tags = fm.tags.clone();
        index_note(
            &id,
            &title,
            &tags_to_db(&tags),
            &path_str,
            &created,
            &updated,
            &body,
        )?;
        found.insert(id.clone());
        metas.push(NoteMeta {
            id,
            title,
            tags,
            created,
            updated,
            excerpt: excerpt_of(&body),
        });
    }

    // 清理文件已不存在的索引记录(FTS + 元数据)
    purge_missing(&found)?;

    metas.sort_by(|a, b| b.updated.cmp(&a.updated));
    Ok(metas)
}

/// 删除 DB 中文件已不存在的笔记记录。
fn purge_missing(found: &HashSet<String>) -> Result<(), String> {
    let conn = db::conn().lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT rid, id FROM notes")
        .map_err(|e| e.to_string())?;
    let rows: Vec<(i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<_>>()
        .map_err(|e| e.to_string())?;
    drop(stmt);
    for (rid, id) in rows {
        if !found.contains(&id) {
            let _ = conn.execute("DELETE FROM notes_fts WHERE rowid=?1", [rid]);
            let _ = conn.execute("DELETE FROM notes WHERE rid=?1", [rid]);
        }
    }
    Ok(())
}

/// 读取单条笔记完整内容(以文件为准)。
#[tauri::command]
pub async fn notes_get(id: String) -> Result<NoteDoc, String> {
    crate::memory::validate_id(&id)?;
    let path = notes_dir().join(format!("{id}.md"));
    let (fm, body) = read_note_file(&path).ok_or_else(|| format!("笔记不存在: {id}"))?;
    Ok(NoteDoc {
        id,
        title: fm.title,
        tags: fm.tags,
        created: fm.created,
        updated: fm.updated,
        body,
        path: path.to_string_lossy().to_string(),
    })
}

/// 新建或覆盖保存笔记(id 为空 = 新建)。返回保存后的完整内容。
#[tauri::command]
pub async fn notes_save(
    id: Option<String>,
    title: String,
    tags: Vec<String>,
    body: String,
) -> Result<NoteDoc, String> {
    save_note_sync(id, title, tags, body)
}

/// 保存核心(同步):命令与「文献摘录转笔记」共用,避免第二套落盘逻辑。
pub(crate) fn save_note_sync(
    id: Option<String>,
    title: String,
    tags: Vec<String>,
    body: String,
) -> Result<NoteDoc, String> {
    let dir = notes_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("mkdir {} failed: {e}", dir.display()))?;

    let is_new = id.as_deref().map(|s| s.trim().is_empty()).unwrap_or(true);
    let note_id = if is_new {
        new_session_id()
    } else {
        let v = id.ok_or("缺少笔记 id")?.trim().to_string();
        crate::memory::validate_id(&v)?;
        v
    };
    let path = dir.join(format!("{note_id}.md"));

    let now = chrono::Local::now().to_rfc3339();
    // 保留原 created(文件优先,其次沿用本次新建时间)
    let created = if is_new {
        now.clone()
    } else {
        read_note_file(&path)
            .map(|(fm, _)| fm.created)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| now.clone())
    };

    let fm = NoteFrontmatter {
        id: note_id.clone(),
        title: title.trim().to_string(),
        tags: tags
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        created: created.clone(),
        updated: now.clone(),
    };
    let text = render_note(&fm, &body);
    fs::write(&path, &text).map_err(|e| format!("write {} failed: {e}", path.display()))?;

    index_note(
        &note_id,
        &fm.title,
        &tags_to_db(&fm.tags),
        &path.to_string_lossy(),
        &created,
        &now,
        &body,
    )?;
    // W6 D-01:自动快照默认关闭;开启后按时间/体积节流,失败不影响保存。
    crate::doc_versions::auto_after_save(&note_id, &path, &fm.title, &text);

    Ok(NoteDoc {
        id: note_id,
        title: fm.title,
        tags: fm.tags,
        created,
        updated: now,
        body,
        path: path.to_string_lossy().to_string(),
    })
}

/// 一键重新导入预置知识库(预置术语表/速查):
/// 恢复被删条目 + 按章节/表格合并(用户数据零丢失),返回弹窗报告。
#[tauri::command]
pub async fn notes_reimport_presets() -> Result<crate::notes_presets::ReimportReport, String> {
    crate::notes_presets::reimport_and_index()
}

/// 删除笔记(同时清理 md 文件与 FTS 索引)。
#[tauri::command]
pub async fn notes_delete(id: String) -> Result<(), String> {
    crate::memory::validate_id(&id)?;
    let path = notes_dir().join(format!("{id}.md"));
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("remove {} failed: {e}", path.display()))?;
    }
    let conn = db::conn().lock().map_err(|e| e.to_string())?;
    if let Ok(rid) = conn.query_row("SELECT rid FROM notes WHERE id=?1", [&id], |r| {
        r.get::<_, i64>(0)
    }) {
        let _ = conn.execute("DELETE FROM notes_fts WHERE rowid=?1", [rid]);
        let _ = conn.execute("DELETE FROM notes WHERE rid=?1", [rid]);
    }
    Ok(())
}

#[cfg(test)]
#[path = "notes_tests.rs"]
mod tests;
