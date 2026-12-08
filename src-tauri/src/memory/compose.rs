//! 三层记忆注入:`memory_compose` 的唯一实现(后端为准)。
//!
//! 顺序固定为 项目 → 会话 → 全局;每层独立预算(默认 300 / 800 / 1500),
//! `pinned` 永不裁剪,其余按「资料 → 文档 → 自定义 → 待办 → 偏好 → 事实 → 摘要」
//! 由低到高保留。返回实际 tokens、每层用量与被裁剪条目,供 UI 注入预览。

use rusqlite::Connection;
use serde::Serialize;

use super::entries::{self, Entry};
use super::render;
use super::settings;

#[derive(Debug, Clone, Serialize)]
pub struct DroppedEntry {
    pub id: i64,
    pub scope: String,
    pub kind: String,
    pub title: String,
    /// strategy = 当前注入策略本就排除;budget = 预算不足被裁
    pub reason: &'static str,
    /// 该条原本占用的 tokens(便于判断收紧预算能省多少)
    pub tokens: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ComposeLayer {
    pub scope: String,
    pub tokens: usize,
    pub budget: usize,
    pub count: usize,
    pub dropped: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ComposeResult {
    pub text: String,
    pub tokens: usize,
    pub budget: usize,
    pub layers: Vec<ComposeLayer>,
    pub dropped: Vec<DroppedEntry>,
    /// 注入涉及的项目 id(无项目为空)。
    pub project_id: Option<String>,
}

/// 条目保真优先级(越大越先保留)。
fn keep_rank(kind: &str) -> u8 {
    match kind {
        "summary" => 6,
        "fact" | "decision" | "term" => 5,
        "preference" => 4,
        "todo" => 3,
        "custom" => 2,
        "doc" => 1,
        _ => 0, // material
    }
}

fn strategy_allows(strategy: &str, kind: &str) -> bool {
    match strategy {
        "none" => false,
        "summary" => kind == "summary",
        "full" => true,
        // hybrid:除资料正文外的结构化记忆
        _ => kind != "material",
    }
}

fn token_cost(text: &str) -> usize {
    super::budget::estimate_tokens(text)
}

/// 组装某一层:返回 (文本, tokens, 条数, 被裁剪条目)。
///
/// tokens 含 `[[层名]]` 头,与实际注入文本同口径;这样三层 tokens 之和与总 tokens 的偏差
/// 只剩块间空行,预算对比不会出现「每层都没超、合计却超」的错觉。
/// `pinned` 永不被裁剪(预算不足时宁可小幅超限,也不丢用户锁定的条目)。
fn compose_layer(
    list: Vec<Entry>,
    scope: &str,
    label: &str,
    budget: usize,
    strategy: &str,
) -> (String, usize, usize, Vec<DroppedEntry>) {
    let head_cost = token_cost(&format!("[[{label}]]"));
    let mut dropped: Vec<DroppedEntry> = Vec::new();
    let mut items: Vec<Entry> = Vec::new();
    for e in list {
        if e.status != "active" {
            continue;
        }
        if !strategy_allows(strategy, &e.kind) {
            dropped.push(DroppedEntry {
                id: e.id,
                scope: scope.into(),
                kind: e.kind.clone(),
                title: e.title.clone(),
                reason: "strategy",
                tokens: token_cost(&render::render_line(&e)),
            });
            continue;
        }
        items.push(e);
    }
    // pinned 最高,其次按保留优先级;同层内按 id 升序(而非更新时间),
    // 这样编辑某条记忆不会重排整块 —— 保持注入前缀稳定,提升 prompt cache 命中。
    items.sort_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then(keep_rank(&b.kind).cmp(&keep_rank(&a.kind)))
            .then(a.id.cmp(&b.id))
    });
    let mut lines: Vec<String> = Vec::new();
    let mut used = head_cost;
    for e in items {
        let line = render::render_line(&e);
        let cost = token_cost(&line) + 1;
        if used + cost > budget && !e.pinned {
            dropped.push(DroppedEntry {
                id: e.id,
                scope: scope.into(),
                kind: e.kind,
                title: e.title,
                reason: "budget",
                tokens: cost,
            });
            continue;
        }
        lines.push(line);
        used += cost;
    }
    let count = lines.len();
    let text = lines.join("\n");
    (text, used, count, dropped)
}

fn block(title: &str, body: &str) -> String {
    if body.trim().is_empty() {
        String::new()
    } else {
        format!("[[{title}]]\n{body}\n")
    }
}

/// 记忆注入块的识别标记(前端 `composeSystemPrompt` 与后端兜底共用)。
pub const INJECT_MARK: &str = "以下是关于当前会话的记忆";

/// 后端兜底注入:system 里还没有记忆块时,把 `text` 追加到首个 system 消息
/// (没有 system 则新建)。返回是否实际写入,便于调用方决定是否记日志。
pub fn ensure_injected(messages: &mut Vec<crate::provider::ChatMessage>, text: &str) -> bool {
    if text.trim().is_empty() {
        return false;
    }
    if messages
        .iter()
        .any(|m| m.role == "system" && m.content.contains(INJECT_MARK))
    {
        return false;
    }
    let injected = format!(
        "{INJECT_MARK}(memory.md),请在回答时参考:\n\n{}",
        text.trim()
    );
    match messages.iter_mut().find(|m| m.role == "system") {
        Some(sys) => {
            sys.content.push_str("\n\n");
            sys.content.push_str(&injected);
        }
        None => messages.insert(
            0,
            crate::provider::ChatMessage {
                role: "system".into(),
                content: injected,
                ..Default::default()
            },
        ),
    }
    true
}

/// 三层记忆注入(项目 → 会话 → 全局)。
pub fn compose(
    conn: &Connection,
    session_id: &str,
    strategy: &str,
) -> Result<ComposeResult, String> {
    let cfg = settings::load();
    let project_id: Option<String> = conn
        .query_row(
            // 归档项目:记忆保留但不参与注入
            "SELECT s.project_id FROM sessions s JOIN projects p ON p.id=s.project_id \
             WHERE s.id=?1 AND p.archived=0",
            rusqlite::params![session_id],
            |r| r.get(0),
        )
        .ok()
        .flatten()
        .filter(|p: &String| !p.is_empty());

    let mut layers = Vec::new();
    let mut dropped = Vec::new();
    let mut parts: Vec<String> = Vec::new();

    if let Some(pid) = project_id.as_deref() {
        let list = entries::list(conn, Some("project"), Some(pid), Some("active"), None)?;
        let (text, tokens, count, d) =
            compose_layer(list, "project", "项目", cfg.budget_project, strategy);
        dropped.extend(d.clone());
        layers.push(ComposeLayer {
            scope: "project".into(),
            tokens,
            budget: cfg.budget_project,
            count,
            dropped: d.len(),
        });
        parts.push(block("项目", &text));
    }
    {
        let list = entries::list(
            conn,
            Some("session"),
            Some(session_id),
            Some("active"),
            None,
        )?;
        let (text, tokens, count, d) =
            compose_layer(list, "session", "会话", cfg.budget_session, strategy);
        dropped.extend(d.clone());
        layers.push(ComposeLayer {
            scope: "session".into(),
            tokens,
            budget: cfg.budget_session,
            count,
            dropped: d.len(),
        });
        parts.push(block("会话", &text));
    }
    {
        let list = entries::list(conn, Some("global"), Some(""), Some("active"), None)?;
        let (text, tokens, count, d) =
            compose_layer(list, "global", "全局", cfg.budget_global, strategy);
        dropped.extend(d.clone());
        layers.push(ComposeLayer {
            scope: "global".into(),
            tokens,
            budget: cfg.budget_global,
            count,
            dropped: d.len(),
        });
        parts.push(block("全局", &text));
    }

    let text = parts
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let tokens = token_cost(&text);
    let budget = cfg.budget_global + cfg.budget_project + cfg.budget_session;
    Ok(ComposeResult {
        text,
        tokens,
        budget,
        layers,
        dropped,
        project_id: project_id.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_rank_prefers_summary_and_drops_material_first() {
        assert!(keep_rank("summary") > keep_rank("fact"));
        assert!(keep_rank("fact") > keep_rank("todo"));
        assert!(keep_rank("todo") > keep_rank("custom"));
        assert!(keep_rank("custom") > keep_rank("doc"));
        assert!(keep_rank("doc") > keep_rank("material"));
    }

    #[test]
    fn strategy_scope_filter() {
        assert!(!strategy_allows("none", "summary"));
        assert!(strategy_allows("summary", "summary"));
        assert!(!strategy_allows("summary", "fact"));
        assert!(strategy_allows("full", "material"));
        assert!(!strategy_allows("hybrid", "material"));
        assert!(strategy_allows("hybrid", "fact"));
    }

    #[test]
    fn block_skips_empty_body() {
        assert_eq!(block("会话", ""), "");
        assert_eq!(block("会话", "x"), "[[会话]]\nx\n");
    }

    fn msg(role: &str, content: &str) -> crate::provider::ChatMessage {
        crate::provider::ChatMessage {
            role: role.into(),
            content: content.into(),
            ..Default::default()
        }
    }

    #[test]
    fn ensure_injected_appends_once() {
        let mut messages = vec![msg("system", "基座"), msg("user", "hi")];
        assert!(ensure_injected(&mut messages, "[[会话]]\n- 事实"));
        assert!(messages[0].content.starts_with("基座"));
        assert!(messages[0].content.contains(INJECT_MARK));
        assert!(!ensure_injected(&mut messages, "[[会话]]\n- 事实"));
        assert_eq!(messages[0].content.matches(INJECT_MARK).count(), 1);
    }

    #[test]
    fn ensure_injected_creates_system_when_missing() {
        let mut messages = vec![msg("user", "hi")];
        assert!(ensure_injected(&mut messages, "[[全局]]\n- 偏好"));
        assert_eq!(messages[0].role, "system");
        assert!(messages[0].content.contains("[[全局]]"));
        assert!(!ensure_injected(&mut messages, ""));
    }

    fn entry(id: i64, content: &str, updated: &str) -> Entry {
        Entry {
            id,
            scope: "session".into(),
            owner_id: "s1".into(),
            kind: "fact".into(),
            title: String::new(),
            content: content.into(),
            source: "manual".into(),
            status: "active".into(),
            pinned: false,
            confidence: 1.0,
            dedupe_key: String::new(),
            source_session: None,
            source_msg_id: None,
            created: updated.into(),
            updated: updated.into(),
        }
    }

    #[test]
    fn layer_order_is_stable_by_id_not_updated() {
        // 输入顺序故意打乱且 updated 与 id 相反:输出必须按 id 升序,
        // 这样编辑条目不会重排注入块,缓存前缀保持稳定。
        let list = vec![
            entry(2, "第二条", "2026-12-05T10:00:00+08:00"),
            entry(1, "第一条", "2026-12-05T12:00:00+08:00"),
        ];
        let (text, _, count, dropped) = compose_layer(list, "session", "会话", 1000, "hybrid");
        assert_eq!(count, 2);
        assert!(dropped.is_empty());
        assert!(text.find("第一条").unwrap() < text.find("第二条").unwrap());
    }

    #[test]
    fn layer_tokens_include_heading_and_match_budget() {
        // 层 tokens 必须含 `[[会话]]` 头:否则每层都「没超」而合计超限。
        let list = vec![entry(1, "一条事实", "2026-12-05T10:00:00+08:00")];
        let (_, tokens, _, _) = compose_layer(list, "session", "会话", 1000, "hybrid");
        let line = token_cost("- 一条事实\n");
        assert!(tokens > line, "层用量应含标题头");
        assert!(tokens <= 1000);
    }

    #[test]
    fn pinned_entry_is_never_dropped_by_budget() {
        let mut pinned = entry(1, &"很长的内容".repeat(200), "2026-12-05T10:00:00+08:00");
        pinned.pinned = true;
        let mut normal = entry(2, &"另一条".repeat(200), "2026-12-05T10:00:00+08:00");
        normal.pinned = false;
        let (text, tokens, count, dropped) =
            compose_layer(vec![normal, pinned], "session", "会话", 10, "hybrid");
        assert_eq!(count, 1, "只有 pinned 那条留下");
        assert!(text.contains("很长的内容"));
        assert!(tokens > 10, "pinned 宁可超限也不丢");
        assert_eq!(dropped.len(), 1);
        assert_eq!(dropped[0].reason, "budget");
        assert!(dropped[0].tokens > 0);
    }

    #[test]
    fn strategy_excluded_entries_are_reported_with_reason() {
        let mut doc = entry(1, "文档正文", "2026-12-05T10:00:00+08:00");
        doc.kind = "material".into();
        let (text, _, count, dropped) = compose_layer(vec![doc], "session", "会话", 1000, "hybrid");
        assert_eq!(count, 0);
        assert!(text.is_empty());
        assert_eq!(dropped.len(), 1);
        assert_eq!(dropped[0].reason, "strategy");
    }
}
