//! 记忆迁移:Markdown 章节 ↔ 条目、旧 MCP JSONL → 条目/关系。
//!
//! 两条铁律:
//! 1. **幂等**:同一份 Markdown 反复回读,按 `dedupe_key` 命中已有条目,不产生重复;
//! 2. **不阻塞启动**:解析失败只保留原文/跳过坏行,启动流程不因迁移报错中断。

use rusqlite::Connection;

use super::entries::{self, EntryInput};
use super::render;

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedEntry {
    pub kind: String,
    pub title: String,
    pub content: String,
    pub pinned: bool,
}

/// 去掉 frontmatter(--- ... ---),返回正文。
fn strip_frontmatter(text: &str) -> &str {
    let t = text.trim_start();
    if !t.starts_with("---") {
        return text;
    }
    if let Some(end) = t[3..].find("\n---") {
        let after = 3 + end + 4;
        return t.get(after..).unwrap_or("");
    }
    text
}

/// 解析 Markdown 为条目列表。识别:
/// - `# 章节` → kind(见 `render::kind_for_heading`);
/// - `- ` / `* ` 列表项,`- [ ]` / `- [x]` 强制 todo;
/// - `- ★ **标题**：正文` 还原 pinned / title / content;
/// - 两格缩进的续行并入上一条正文。
pub fn parse_markdown(text: &str) -> Vec<ParsedEntry> {
    let body = strip_frontmatter(text);
    let mut out: Vec<ParsedEntry> = Vec::new();
    let mut kind = "custom".to_string();
    for raw in body.lines() {
        let line = raw.trim_end();
        let trimmed = line.trim_start();
        if let Some(h) = trimmed
            .strip_prefix("###")
            .or_else(|| trimmed.strip_prefix("##"))
            .or_else(|| trimmed.strip_prefix("#"))
        {
            kind = render::kind_for_heading(h).to_string();
            continue;
        }
        // 续行:两格以上缩进且已有条目
        if (line.starts_with("  ") || line.starts_with('\t')) && !trimmed.is_empty() {
            if let Some(last) = out.last_mut() {
                last.content.push('\n');
                last.content.push_str(trimmed);
            }
            continue;
        }
        let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("+ "))
        else {
            continue;
        };
        let mut rest = rest.trim();
        if rest.is_empty() {
            continue;
        }
        let mut entry_kind = kind.clone();
        let mut checked: Option<String> = None;
        // 复选框 → 待办
        if let Some(r) = rest.strip_prefix("[ ] ") {
            entry_kind = "todo".into();
            rest = r.trim();
        } else if let Some(r) = rest
            .strip_prefix("[x] ")
            .or_else(|| rest.strip_prefix("[X] "))
        {
            entry_kind = "todo".into();
            checked = Some(format!("已完成：{}", r.trim()));
        }
        let mut rest = checked.as_deref().unwrap_or(rest);
        let mut pinned = false;
        if let Some(r) = rest.strip_prefix("★ ") {
            pinned = true;
            rest = r.trim();
        }
        if rest.is_empty() {
            continue;
        }
        // **标题**：正文
        let (title, content) = if let Some(after) = rest.strip_prefix("**")
            && let Some(pos) = after.find("**")
        {
            let title = after[..pos].trim().to_string();
            let tail = after[pos + 2..]
                .trim_start_matches(['：', ':', ' '])
                .trim()
                .to_string();
            (title, tail)
        } else {
            match rest.char_indices().find(|(_, c)| *c == '：' || *c == ':') {
                Some((pos, ch)) if pos <= 40 => {
                    let title = rest[..pos].trim().to_string();
                    let tail = rest[pos + ch.len_utf8()..].trim().to_string();
                    if title.is_empty() || tail.is_empty() {
                        (String::new(), rest.to_string())
                    } else {
                        (title, tail)
                    }
                }
                _ => (String::new(), rest.to_string()),
            }
        };
        let content = content.trim();
        if content.is_empty() && title.is_empty() {
            continue;
        }
        out.push(ParsedEntry {
            kind: entry_kind,
            title: title.chars().take(80).collect(),
            content: content.chars().take(4000).collect(),
            pinned,
        });
    }
    out
}

/// 用 Markdown 覆盖某个作用域的 active 条目(按 dedupe_key 增量对齐)。
///
/// - 命中:内容不同才更新(自动产生条目版本);
/// - 未命中:新建 active 条目;
/// - 文件里已删除的 active 条目:从库中删除(candidate/archived 不受影响)。
pub fn apply_markdown(
    conn: &Connection,
    scope: &str,
    owner_id: &str,
    text: &str,
    source: &str,
) -> Result<usize, String> {
    let parsed = parse_markdown(text);
    let existing = entries::list(conn, Some(scope), Some(owner_id), Some("active"), None)?;
    let mut by_key: std::collections::HashMap<String, entries::Entry> = existing
        .into_iter()
        .map(|e| (e.dedupe_key.clone(), e))
        .collect();
    let mut changed = 0usize;
    for p in &parsed {
        let key = entries::dedupe_key(&p.kind, &p.title, &p.content);
        if let Some(old) = by_key.remove(&key) {
            if old.title != p.title
                || old.content != p.content
                || old.kind != p.kind
                || old.pinned != p.pinned
            {
                entries::update(
                    conn,
                    entries::EntryPatch {
                        id: old.id,
                        title: Some(p.title.clone()),
                        content: Some(p.content.clone()),
                        kind: Some(p.kind.clone()),
                        pinned: Some(p.pinned),
                        status: None,
                    },
                    "markdown_import",
                )?;
                changed += 1;
            }
            continue;
        }
        let input = EntryInput {
            scope: scope.into(),
            owner_id: owner_id.into(),
            kind: p.kind.clone(),
            title: p.title.clone(),
            content: p.content.clone(),
            source: source.into(),
            status: Some("active".into()),
            pinned: p.pinned,
            confidence: 1.0,
            source_session: if scope == "session" {
                Some(owner_id.to_string())
            } else {
                None
            },
            source_msg_id: None,
        };
        entries::create(conn, input)?;
        changed += 1;
    }
    // 文件里已不存在的 active 条目:删除(候选与归档保留)
    for (_, old) in by_key {
        entries::delete(conn, old.id)?;
        changed += 1;
    }
    Ok(changed)
}

/// 会话首次迁移:库中无条目且 memory.md 有实质内容时,把章节导入条目。
/// 返回是否发生迁移。
pub fn migrate_session(conn: &Connection, session_id: &str) -> Result<bool, String> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM memory_entries WHERE scope='session' AND owner_id=?1",
            rusqlite::params![session_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if count > 0 {
        return Ok(false);
    }
    let path = super::memory_path(session_id);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(false);
    };
    let parsed = parse_markdown(&text);
    if parsed.is_empty() {
        return Ok(false);
    }
    apply_markdown(conn, "session", session_id, &text, "legacy")?;
    entries::audit(
        conn,
        "migrate",
        "session",
        session_id,
        None,
        &format!("{} entries", parsed.len()),
    )?;
    Ok(true)
}

/// 启动时迁移:遍历会话补条目(幂等);再导入旧 MCP JSONL。
pub fn migrate_all(conn: &Connection) -> Result<(), String> {
    let ids: Vec<String> = {
        let mut stmt = conn
            .prepare("SELECT id FROM sessions")
            .map_err(|e| e.to_string())?;
        stmt.query_map([], |r| r.get(0))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect()
    };
    for id in ids {
        if let Err(e) = migrate_session(conn, &id) {
            log::warn!("[memory] 会话 {id} 迁移失败(跳过): {e}");
        }
    }
    if let Err(e) = migrate_legacy_jsonl(conn) {
        log::warn!("[memory] 旧长期记忆导入失败(跳过): {e}");
    }
    Ok(())
}

/// 旧 `data/mcp-memory.jsonl` → 全局条目 + 关系(幂等,原文件保留只读归档)。
pub fn migrate_legacy_jsonl(conn: &Connection) -> Result<(usize, usize), String> {
    let mut settings = super::settings::load();
    if settings.legacy_imported {
        return Ok((0, 0));
    }
    let path = crate::paths::data_dir().join("mcp-memory.jsonl");
    let Ok(text) = std::fs::read_to_string(&path) else {
        settings.legacy_imported = true;
        let _ = super::settings::save(&settings);
        return Ok((0, 0));
    };
    let mut imported_entries = 0usize;
    let mut imported_relations = 0usize;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        match v.get("type").and_then(|t| t.as_str()) {
            Some("entity") => {
                let Some(name) = v.get("name").and_then(|x| x.as_str()) else {
                    continue;
                };
                let observations: Vec<String> = v
                    .get("observations")
                    .and_then(|x| x.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|o| o.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                let content = if observations.is_empty() {
                    format!(
                        "类型：{}",
                        v.get("entityType")
                            .and_then(|x| x.as_str())
                            .unwrap_or("unknown")
                    )
                } else {
                    observations.join("\n")
                };
                let input = EntryInput {
                    scope: "global".into(),
                    owner_id: String::new(),
                    kind: "fact".into(),
                    title: name.to_string(),
                    content,
                    source: "legacy".into(),
                    status: Some("active".into()),
                    pinned: false,
                    confidence: 1.0,
                    source_session: None,
                    source_msg_id: None,
                };
                // legacy 内容可能命中密钥模式:拒绝入库但不阻断其余行
                if entries::upsert(conn, input).is_ok() {
                    imported_entries += 1;
                }
            }
            Some("relation") => {
                let (Some(from), Some(to)) = (
                    v.get("from").and_then(|x| x.as_str()),
                    v.get("to").and_then(|x| x.as_str()),
                ) else {
                    continue;
                };
                let relation_type = v
                    .get("relationType")
                    .and_then(|x| x.as_str())
                    .unwrap_or("related_to");
                if entries::upsert_relation(conn, "global", "", from, to, relation_type, "legacy")
                    .is_ok()
                {
                    imported_relations += 1;
                }
            }
            _ => {}
        }
    }
    settings.legacy_imported = true;
    super::settings::save(&settings)?;
    entries::audit(
        conn,
        "migrate_legacy",
        "global",
        "",
        None,
        &format!("entries={imported_entries} relations={imported_relations}"),
    )?;
    Ok((imported_entries, imported_relations))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sections_bullets_and_pins() {
        let md = "---\nid: x\n---\n\n# 会话摘要\n\n- **目标**：完成记忆改造\n\n\
                  # 关键事实与结论\n\n- ★ **技术栈**：统一用 pnpm\n- 结论：先表后文件\n\n\
                  # 待办 / 未决问题\n\n- [ ] 补测试\n- [x] 设计表结构";
        let parsed = parse_markdown(md);
        assert_eq!(parsed.len(), 5);
        assert_eq!(parsed[0].kind, "summary");
        assert_eq!(parsed[0].title, "目标");
        assert_eq!(parsed[1].kind, "fact");
        assert!(parsed[1].pinned);
        assert_eq!(parsed[1].title, "技术栈");
        assert_eq!(parsed[2].title, "结论");
        assert_eq!(parsed[3].kind, "todo");
        assert!(parsed[3].content.contains("补测试"));
        assert_eq!(parsed[4].kind, "todo");
        assert_eq!(parsed[4].title, "已完成");
    }

    #[test]
    fn multiline_continuation_is_merged() {
        let md = "# 资料\n\n- **文档**：第一行\n  第二行\n";
        let parsed = parse_markdown(md);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].content, "第一行\n第二行");
    }

    #[test]
    fn template_with_empty_sections_parses_to_nothing() {
        let t = crate::memory::template::render("abc123de", "t", "m");
        assert!(parse_markdown(&t).is_empty());
    }
}
