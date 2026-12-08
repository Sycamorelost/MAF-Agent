//! 条目 → memory.md 渲染副本。
//!
//! 事实源是 `memory_entries`;本模块只负责把 active 条目按 kind 分节渲染成 Markdown,
//! 供注入预览、外部编辑与迁移回读使用。渲染结果必须能被 `migrate::parse_markdown`
//! 无损回读(同一 title/content 得到同一 dedupe_key,重复回写不产生新条目)。

use std::path::PathBuf;

use rusqlite::Connection;

use super::entries::{self, Entry};

/// 渲染时的 kind 顺序(同章节的 kind 按此顺序合并)。
const KIND_ORDER: [&str; 9] = [
    "summary",
    "fact",
    "decision",
    "term",
    "preference",
    "todo",
    "doc",
    "material",
    "custom",
];

pub fn heading_for(kind: &str, scope: &str) -> &'static str {
    match kind {
        "summary" => {
            if scope == "session" {
                "会话摘要"
            } else {
                "摘要"
            }
        }
        "fact" | "decision" | "term" => "关键事实与结论",
        "preference" => "用户偏好与约束",
        "todo" => "待办 / 未决问题",
        "doc" => "文档摘要",
        "material" => "资料",
        _ => "自定义",
    }
}

/// 章节标题 → kind(迁移/外部编辑回读用)。未知标题归 custom。
pub fn kind_for_heading(heading: &str) -> &'static str {
    let h = heading.trim();
    if h.starts_with("会话摘要") || h == "摘要" {
        "summary"
    } else if h.starts_with("关键事实") || h.starts_with("结论") {
        "fact"
    } else if h.starts_with("用户偏好") || h.starts_with("偏好") {
        "preference"
    } else if h.starts_with("待办") || h.starts_with("未决") {
        "todo"
    } else if h.starts_with("文档摘要") || h.starts_with("文档") {
        "doc"
    } else if h.starts_with("资料") {
        "material"
    } else if h.starts_with("决策") {
        "decision"
    } else if h.starts_with("术语") {
        "term"
    } else {
        "custom"
    }
}

/// 单条渲染为一行 Markdown 列表项(pinned 用 ★ 标记,多行正文缩进两格)。
pub fn render_line(e: &Entry) -> String {
    let mut s = String::from("- ");
    if e.pinned {
        s.push_str("★ ");
    }
    if !e.title.trim().is_empty() {
        s.push_str(&format!("**{}**：", e.title.trim()));
    }
    s.push_str(&e.content.replace('\n', "\n  "));
    s
}

/// 渲染某个作用域的 active 条目正文(不含 frontmatter)。
pub fn render_body(conn: &Connection, scope: &str, owner_id: &str) -> Result<String, String> {
    let list = entries::list(conn, Some(scope), Some(owner_id), Some("active"), None)?;
    let mut out = String::new();
    for (i, kind) in KIND_ORDER.iter().enumerate() {
        let group: Vec<&Entry> = list.iter().filter(|e| e.kind == *kind).collect();
        if group.is_empty() {
            continue;
        }
        if i > 0 && !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&format!("# {}\n\n", heading_for(kind, scope)));
        // 按 id 升序渲染:编辑条目只影响自身行,不重排整节(减少副本 diff 与缓存失效)。
        let mut group = group;
        group.sort_by_key(|e| e.id);
        for e in group {
            out.push_str(&render_line(e));
            out.push('\n');
        }
    }
    Ok(out.trim_end().to_string())
}

/// 渲染并写入作用域文件(会话 / 项目 / 全局)。
/// 会话走整篇 memory.md 的版本快照;项目/全局只落渲染副本。
pub fn write_scope(conn: &Connection, scope: &str, owner_id: &str) -> Result<PathBuf, String> {
    let body = render_body(conn, scope, owner_id)?;
    match scope {
        "session" => {
            let content = super::compose_session_file(conn, owner_id, &body)?;
            // 条目级版本已由 entries 记录;这里只刷新渲染副本,不重复整篇快照,
            // 也避免在已持有连接锁时再次加锁。
            std::fs::write(super::memory_path(owner_id), content)
                .map_err(|e| format!("写会话记忆副本失败: {e}"))?;
            let _ = conn.execute(
                "UPDATE sessions SET updated=?1 WHERE id=?2",
                rusqlite::params![chrono::Local::now().to_rfc3339(), owner_id],
            );
            Ok(super::memory_path(owner_id))
        }
        "project" => {
            let path = super::project_memory_path(owner_id);
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("mkdir failed: {e}"))?;
            }
            let text = format!("# 项目记忆\n\n{body}\n");
            std::fs::write(&path, text).map_err(|e| format!("写项目记忆失败: {e}"))?;
            Ok(path)
        }
        _ => {
            let path = super::global_memory_path();
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("mkdir failed: {e}"))?;
            }
            let text = format!("# 全局记忆\n\n{body}\n");
            std::fs::write(&path, text).map_err(|e| format!("写全局记忆失败: {e}"))?;
            Ok(path)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(kind: &str, title: &str, content: &str, pinned: bool) -> Entry {
        Entry {
            id: 1,
            scope: "session".into(),
            owner_id: "s1".into(),
            kind: kind.into(),
            title: title.into(),
            content: content.into(),
            source: "manual".into(),
            status: "active".into(),
            pinned,
            confidence: 1.0,
            dedupe_key: String::new(),
            source_session: None,
            source_msg_id: None,
            created: String::new(),
            updated: String::new(),
        }
    }

    #[test]
    fn heading_mapping_covers_all_kinds() {
        for k in KIND_ORDER {
            assert!(!heading_for(k, "session").is_empty());
            assert!(!heading_for(k, "project").is_empty());
        }
        assert_eq!(heading_for("todo", "session"), "待办 / 未决问题");
        assert_eq!(heading_for("summary", "global"), "摘要");
    }

    #[test]
    fn heading_roundtrip_to_kind() {
        for k in KIND_ORDER {
            let h = heading_for(k, "session");
            let back = kind_for_heading(h);
            // fact/decision/term 共用一节,回读统一为 fact
            if matches!(k, "decision" | "term") {
                assert_eq!(back, "fact");
            } else {
                assert_eq!(back, k);
            }
        }
    }

    #[test]
    fn line_contains_pin_title_and_multiline_indent() {
        let line = render_line(&entry("fact", "技术栈", "第一行\n第二行", true));
        assert!(line.starts_with("- ★ **技术栈**："));
        assert!(line.contains("\n  第二行"));
    }
}
