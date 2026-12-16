//! memory.md 管线核心 API。
//!
//! 对应 plan/01-phase1-mvp.md §3.2:
//!   create_session / read_memory / write_memory / watch_memory / summarize_memory
//!
//! 数据落盘(架构文档 idea/01-architecture.md):
//!   data\conversations\{id}\memory.md
//!   data\conversations\{id}\memory.versions\{时间戳}.md   (保留最近 20 版)

use std::{fs, path::PathBuf};

use chrono::Local;
use rand::Rng;

use crate::db;

use versions::prune_versions;

pub mod budget;
pub mod compose;
/// W2.5 可选字段加密执行器(默认关闭)。
pub mod crypt;
pub mod entries;
mod entries_meta;
#[cfg(test)]
mod entries_tests;
mod entries_write;
pub mod frontmatter;
pub mod migrate;
pub mod render;
pub mod settings;
mod similar;
pub mod template;
pub mod watcher;

mod versions;

pub use versions::{list_versions, read_version, rollback_to, snapshot_version};

/// memory_versions 保留的最大份数(可配,先写死 20)
pub const MAX_VERSIONS: usize = 20;

// ---------------- 路径工具 ----------------

/// 校验会话/笔记 id 可安全用于文件路径(CWE-22 路径遍历防护)。
/// 规则:非空、≤64 字符、仅 [a-zA-Z0-9_-],且不含 ".." 序列。
pub fn validate_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id.len() > 64 {
        return Err("id 长度非法".into());
    }
    if id.contains("..") {
        return Err("id 含非法序列".into());
    }
    if !id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("id 含非法字符".into());
    }
    Ok(())
}

/// 会话目录:`<data_dir>/conversations/{id}`
pub fn session_dir(id: &str) -> PathBuf {
    crate::paths::data_dir().join("conversations").join(id)
}

pub fn memory_path(id: &str) -> PathBuf {
    session_dir(id).join("memory.md")
}

pub fn versions_dir(id: &str) -> PathBuf {
    session_dir(id).join("memory.versions")
}

/// 项目记忆渲染副本:`<data_dir>/projects/{id}/memory.md`。
pub fn project_memory_path(project_id: &str) -> PathBuf {
    crate::paths::data_dir()
        .join("projects")
        .join(project_id)
        .join("memory.md")
}

/// 全局记忆渲染副本:`<data_dir>/global-memory.md`。
pub fn global_memory_path() -> PathBuf {
    crate::paths::data_dir().join("global-memory.md")
}

// ---------------- ID 生成 ----------------

/// 8 位 hex 会话 id(从 u32 随机数派生)
pub fn new_session_id() -> String {
    let mut rng = rand::thread_rng();
    format!("{:08x}", rng.r#gen::<u32>())
}

// ---------------- 核心 API ----------------

/// 创建会话:建目录 + 写 memory.md 骨架 + sessions 表插入。
/// 返回 (session_id, memory_file_path)。
pub fn create_session(title: &str, model_id: &str) -> Result<(String, PathBuf), String> {
    let id = new_session_id();
    create_session_with_id(&id, title, model_id).map(|p| (id, p))
}

pub fn create_session_with_id(id: &str, title: &str, model_id: &str) -> Result<PathBuf, String> {
    validate_id(id)?;
    let dir = session_dir(id);
    fs::create_dir_all(&dir).map_err(|e| format!("mkdir {} failed: {e}", dir.display()))?;
    fs::create_dir_all(versions_dir(id)).map_err(|e| format!("mkdir versions failed: {e}"))?;

    let mem = memory_path(id);
    let content = template::render(id, title, model_id);
    fs::write(&mem, content).map_err(|e| format!("write memory.md failed: {e}"))?;

    // sessions 表插入
    let now = Local::now().to_rfc3339();
    let conn = db::conn().lock().map_err(|e| e.to_string())?;
    conn.execute(
        // memory_injection_strategy 显式写 'hybrid':旧库的列默认值仍是 'full',
        // 只改建表默认值对已存在的数据库不生效(ensure_column 不会改写已有列)。
        "INSERT INTO sessions(id, title, created, updated, model_id, memory_version, memory_injection_strategy) \
         VALUES(?1,?2,?3,?3,?4,1,'hybrid')",
        rusqlite::params![id, title, now, model_id],
    )
    .map_err(|e| format!("insert sessions failed: {e}"))?;

    // 初始版本快照(note = "init")
    drop(conn);
    let _ = snapshot_version(id, "init");

    Ok(mem)
}

/// 读取 memory.md,解析 frontmatter + body。
pub fn read_memory(id: &str) -> Result<(frontmatter::Frontmatter, String), String> {
    validate_id(id)?;
    let p = memory_path(id);
    let text = fs::read_to_string(&p).map_err(|e| format!("read {} failed: {e}", p.display()))?;
    frontmatter::parse(&text)
}

/// 把会话标题同步进 memory.md frontmatter 的 conversation 字段。
/// 轻量直写:不产生版本快照、不 bump memory_version(仅元数据对齐,非内容变更)。
/// 文件不存在(会话目录被外部清理)时静默跳过。
pub fn sync_title(id: &str, title: &str) -> Result<(), String> {
    validate_id(id)?;
    let p = memory_path(id);
    if !p.exists() {
        return Ok(());
    }
    let text = fs::read_to_string(&p).map_err(|e| format!("read {} failed: {e}", p.display()))?;
    let (mut fm, body) = frontmatter::parse(&text)?;
    if fm.conversation == title {
        return Ok(());
    }
    fm.conversation = title.to_string();
    fm.updated = Local::now().to_rfc3339();
    let out = frontmatter::render(&fm, &body)?;
    fs::write(&p, out).map_err(|e| format!("write {} failed: {e}", p.display()))?;
    Ok(())
}

/// 写入 memory.md(整段覆盖)。
/// - 先把旧文件快照到 memory.versions/
/// - 插入 memory_versions 表
/// - 清超出 MAX_VERSIONS 的旧版本
/// - 更新 sessions.updated 和 memory_version
///
/// 只负责文件/整篇版本;条目对齐由 `write_memory` 追加执行。
pub fn write_session_file(id: &str, content: &str, note: &str) -> Result<(), String> {
    validate_id(id)?;
    let p = memory_path(id);

    // 先快照旧版本(若存在且与待写内容不同)
    if p.exists() {
        let old = fs::read_to_string(&p).map_err(|e| e.to_string())?;
        if old != content {
            snapshot_version(id, note)?;
        }
    }

    fs::write(&p, content).map_err(|e| format!("write {} failed: {e}", p.display()))?;

    // 更新 sessions
    let now = Local::now().to_rfc3339();
    let conn = db::conn().lock().map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE sessions SET updated=?1, memory_version=memory_version+1 WHERE id=?2",
        rusqlite::params![now, id],
    )
    .map_err(|e| format!("update sessions failed: {e}"))?;

    drop(conn);
    prune_versions(id)?;
    Ok(())
}

/// 写入 memory.md 并把正文回读为条目(外部编辑 / 手动整篇编辑的统一入口)。
///
/// 条目对齐失败只告警,不回滚已写入的文件:用户内容优先,记忆中心下次仍可重建。
pub fn write_memory(id: &str, content: &str, note: &str) -> Result<(), String> {
    write_session_file(id, content, note)?;
    if let Ok(conn) = db::conn().lock()
        && let Err(e) = migrate::apply_markdown(&conn, "session", id, content, "import")
    {
        log::warn!("[memory] 会话 {id} 条目对齐失败: {e}");
    }
    Ok(())
}

/// 用条目渲染出的正文组装完整 memory.md(保留原 frontmatter,更新时间)。
pub fn compose_session_file(
    conn: &rusqlite::Connection,
    id: &str,
    body: &str,
) -> Result<String, String> {
    let (mut fm, _) = read_memory(id).unwrap_or_else(|_| {
        let f = frontmatter::Frontmatter {
            id: id.to_string(),
            created: Local::now().to_rfc3339(),
            ..Default::default()
        };
        (f, String::new())
    });
    fm.updated = Local::now().to_rfc3339();
    let _ = conn;
    frontmatter::render(&fm, body)
}

/// 条目变更后重建某个作用域的渲染副本。
pub fn render_scope(scope: &str, owner_id: &str) -> Result<(), String> {
    let conn = db::conn().lock().map_err(|e| e.to_string())?;
    render::write_scope(&conn, scope, owner_id).map(|_| ())
}

// ---------------- 提炼(占位) ----------------

/// 提炼触发判断(增量口径):只统计「上次提炼之后新增」的消息。
///
/// 触发条件(idea/03-memory-flow.md §2.1):
///   - 距上次提炼已完成 N 轮对话(默认 2)
///   - 新增部分的 token 超阈值(默认 8k)
///
/// 关键修复:旧实现统计全会话消息数,提炼后不清零 → 一旦过阈值就永远返回 true,
/// 导致每次回复后都额外发起一次提炼 LLM 调用。现以 memory.md frontmatter 的
/// `summarized_msg_id` 作为水位线,提炼后自动归零。
pub fn needs_summarize(
    id: &str,
    every_n_rounds: i64,
    token_threshold: i64,
) -> Result<bool, String> {
    let watermark = read_memory(id)
        .map(|(fm, _)| fm.summarized_msg_id)
        .unwrap_or(0);
    let conn = db::conn().lock().map_err(|e| e.to_string())?;
    let (msg_count, total_tokens): (i64, i64) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(tokens),0) FROM messages WHERE session_id=?1 AND id > ?2",
            rusqlite::params![id, watermark],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| e.to_string())?;
    Ok(msg_count >= every_n_rounds * 2 || total_tokens >= token_threshold)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_id_rejects_traversal() {
        assert!(validate_id("deadbeef").is_ok());
        assert!(validate_id("abc-123_x").is_ok());
        assert!(validate_id("").is_err());
        assert!(validate_id("../../etc").is_err());
        assert!(validate_id("..\\windows").is_err());
        assert!(validate_id("a/b").is_err());
        assert!(validate_id("a\\b").is_err());
        assert!(validate_id("a.b").is_err());
        assert!(validate_id(&"x".repeat(65)).is_err());
    }

    #[test]
    fn id_is_8_hex() {
        let id = new_session_id();
        assert_eq!(id.len(), 8);
        assert!(id.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn paths_are_under_data_conversations() {
        let p = session_dir("abc123de");
        let s = p.to_string_lossy();
        assert!(s.contains("conversations"));
        assert!(s.ends_with("abc123de"));
    }

    #[test]
    fn template_renders_six_known_sections() {
        let t = template::render("deadbeef", "集成测试", "gpt-5.2");
        for sec in template::KNOWN_SECTIONS {
            assert!(t.contains(&format!("# {}", sec)));
        }
    }

    #[test]
    fn frontmatter_roundtrip_preserves_extra() {
        let raw = "---\nid: x1\nextra_field: 自定义\n---\n\n# 会话摘要\n\nbody";
        let (fm, body) = frontmatter::parse(raw).unwrap();
        assert_eq!(fm.id, "x1");
        assert!(fm.extra.contains_key("extra_field"));
        let back = frontmatter::render(&fm, &body).unwrap();
        assert!(back.contains("extra_field"));
    }
}
