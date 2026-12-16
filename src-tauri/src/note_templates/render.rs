//! D-02 模板变量渲染(纯函数,不读写磁盘)。
//!
//! 支持:`{{date}}`、`{{date:YYYY-MM-DD}}`(也接受 `%Y-%m-%d` 原生格式)、`{{time}}`、
//! `{{datetime}}`、`{{week}}`、`{{project}}`、`{{selection}}`、`{{title}}`。
//! - 未知变量保持原文(便于发现拼写错误);
//! - 只做一遍替换,替换值里的 `{{...}}` 不会被再次展开。

use chrono::{DateTime, Datelike, Local};

/// 渲染上下文;`now` 由调用方注入,便于测试固定日期。
#[derive(Debug, Clone)]
pub struct RenderContext {
    pub now: DateTime<Local>,
    pub project: String,
    pub selection: String,
    pub title: String,
}

impl RenderContext {
    pub fn new(now: DateTime<Local>) -> Self {
        Self {
            now,
            project: String::new(),
            selection: String::new(),
            title: String::new(),
        }
    }
}

/// 单遍扫描替换模板变量。
pub fn render(text: &str, ctx: &RenderContext) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else { break };
        let inner = &after[..end];
        out.push_str(&rest[..start]);
        match resolve(inner, ctx) {
            Some(value) => out.push_str(&value),
            None => {
                out.push_str("{{");
                out.push_str(inner);
                out.push_str("}}");
            }
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out
}

fn resolve(inner: &str, ctx: &RenderContext) -> Option<String> {
    let (name, arg) = match inner.split_once(':') {
        Some((n, a)) => (n.trim(), Some(a)),
        None => (inner.trim(), None),
    };
    match name {
        "date" => render_date(&ctx.now, arg.unwrap_or("YYYY-MM-DD")),
        "time" => Some(format_tokens(&ctx.now, "HH:mm")),
        "datetime" => Some(format_tokens(&ctx.now, "YYYY-MM-DD HH:mm")),
        "week" => {
            let w = ctx.now.iso_week();
            Some(format!("{}-W{:02}", w.year(), w.week()))
        }
        "project" => Some(ctx.project.clone()),
        "selection" => Some(ctx.selection.clone()),
        "title" => Some(ctx.title.clone()),
        _ => None,
    }
}

/// `date` 的参数:含 `%` 走 chrono 原生格式,否则按 YYYY/MM/DD/HH/mm/ss 记号替换。
fn render_date(now: &DateTime<Local>, fmt: &str) -> Option<String> {
    if fmt.contains('%') {
        return strftime(now, fmt);
    }
    Some(format_tokens(now, fmt))
}

fn strftime(now: &DateTime<Local>, fmt: &str) -> Option<String> {
    use chrono::format::{Item, StrftimeItems};
    if StrftimeItems::new(fmt).any(|item| matches!(item, Item::Error)) {
        return None;
    }
    Some(now.format(fmt).to_string())
}

fn format_tokens(now: &DateTime<Local>, fmt: &str) -> String {
    let mut out = fmt.to_string();
    for (token, value) in [
        ("YYYY", now.format("%Y").to_string()),
        ("YY", now.format("%y").to_string()),
        ("MM", now.format("%m").to_string()),
        ("DD", now.format("%d").to_string()),
        ("HH", now.format("%H").to_string()),
        ("mm", now.format("%M").to_string()),
        ("ss", now.format("%S").to_string()),
    ] {
        out = out.replace(token, &value);
    }
    out
}
