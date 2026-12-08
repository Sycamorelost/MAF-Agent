//! 提炼结果的条目解析与作用域路由(从 summarize.rs 拆出)。
//!
//! 双轨写入的「自动轨道」:LLM 在正文后追加 `<entries>` JSON,这里负责拆包、
//! 按 D3 路由会话 / 项目 / 全局,并遵守全局自动记忆开关与候选设置。

use serde::Deserialize;

use crate::memory::{self, entries};

#[derive(Debug, Clone, Deserialize)]
pub(super) struct EntryDraft {
    #[serde(default)]
    scope: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    content: String,
}

const MAX_DRAFTS: usize = 5;

/// 从输出中拆出 `<entries>...</entries>`;块内 JSON 解析失败时只当正文处理。
pub(super) fn split_entries(raw: &str) -> (String, Vec<EntryDraft>) {
    let Some(start) = raw.find("<entries>") else {
        return (raw.to_string(), Vec::new());
    };
    let Some(end_rel) = raw[start..].find("</entries>") else {
        return (raw.to_string(), Vec::new());
    };
    let end = start + end_rel + "</entries>".len();
    let json = &raw[start + "<entries>".len()..start + end_rel];
    let drafts = serde_json::from_str::<Vec<EntryDraft>>(json.trim()).unwrap_or_default();
    let body = format!("{}{}", &raw[..start], &raw[end..]);
    (body, drafts)
}

/// 条目路由 D3:会话直接生效;项目/全局进候选(按设置);全局自动记忆关闭时跳过。
pub(super) fn apply_drafts(session_id: &str, drafts: Vec<EntryDraft>) {
    let cfg = memory::settings::load();
    if !cfg.auto_memory || drafts.is_empty() {
        return;
    }
    let Ok(conn) = crate::db::conn().lock() else {
        return;
    };
    let project_id: Option<String> = conn
        .query_row(
            "SELECT project_id FROM sessions WHERE id=?1",
            rusqlite::params![session_id],
            |r| r.get(0),
        )
        .ok()
        .flatten()
        .filter(|p: &String| !p.is_empty());
    let mut touched: Vec<(String, String)> = Vec::new();
    for d in drafts.into_iter().take(MAX_DRAFTS) {
        let content = d.content.trim();
        if content.is_empty() {
            continue;
        }
        let kind = if entries::KINDS.contains(&d.kind.as_str()) {
            d.kind.clone()
        } else {
            "fact".into()
        };
        let (scope, owner) = match d.scope.as_str() {
            "project" if project_id.is_some() => (
                "project".to_string(),
                project_id.clone().unwrap_or_default(),
            ),
            "global" => ("global".to_string(), String::new()),
            _ => ("session".to_string(), session_id.to_string()),
        };
        let direct = match scope.as_str() {
            "session" => cfg.direct_session,
            "project" => !cfg.project_candidate,
            _ => !cfg.global_candidate,
        };
        let input = entries::EntryInput {
            scope: scope.clone(),
            owner_id: owner.clone(),
            kind,
            title: d.title.trim().to_string(),
            content: content.to_string(),
            source: "summarize".into(),
            status: Some(if direct { "active" } else { "candidate" }.into()),
            pinned: false,
            confidence: 0.8,
            source_session: Some(session_id.to_string()),
            source_msg_id: None,
        };
        if let Err(e) = entries::upsert(&conn, input) {
            log::warn!("[memory] 提炼条目写入失败(跳过): {e}");
            continue;
        }
        // 会话正文刚由 write_memory 写入(含 LLM 摘要),不在此处重渲染,避免覆盖正文;
        // 项目/全局的渲染副本需要立即反映新条目。
        if scope != "session" && !touched.iter().any(|(s, o)| s == &scope && o == &owner) {
            touched.push((scope, owner));
        }
    }
    drop(conn);
    for (scope, owner) in touched {
        if let Err(e) = memory::render_scope(&scope, &owner) {
            log::warn!("[memory] 提炼条目渲染失败({scope}:{owner}): {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_entries_block_and_keeps_body() {
        let raw = "# 会话摘要\n\n- **目标**：改记忆\n\n<entries>\n[{\"scope\":\"project\",\"kind\":\"fact\",\"title\":\"技术栈\",\"content\":\"统一 pnpm\"}]\n</entries>\n";
        let (body, drafts) = split_entries(raw);
        assert!(body.contains("# 会话摘要"));
        assert!(!body.contains("<entries>"));
        assert_eq!(drafts.len(), 1);
        assert_eq!(drafts[0].scope, "project");
        assert_eq!(drafts[0].title, "技术栈");
    }

    #[test]
    fn malformed_entries_block_is_ignored() {
        let raw = "# 摘要\n\n- a\n\n<entries>\nnot json\n</entries>";
        let (body, drafts) = split_entries(raw);
        assert!(drafts.is_empty());
        assert!(!body.contains("<entries>"));
    }

    #[test]
    fn missing_block_returns_raw() {
        let raw = "# 摘要\n- a";
        let (body, drafts) = split_entries(raw);
        assert_eq!(body, raw);
        assert!(drafts.is_empty());
    }
}
