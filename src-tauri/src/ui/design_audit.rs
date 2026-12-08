//! 静态设计审计:把前端 `designTokens.ts` 的规则迁到 Rust,并补四态覆盖检查。
//!
//! 规则保守:1px/2px 的描边与微调不报;`var(--token)` 不报;令牌定义行本身不报。
//! 结果只作为「缺陷线索」,最终以真实渲染为准。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

const SKIP_DIRS: [&str; 9] = [
    "node_modules",
    "dist",
    "build",
    "target",
    ".git",
    ".next",
    "coverage",
    "vendor",
    "outputs",
];
const MAX_FILES: usize = 400;
const MAX_FILE_BYTES: u64 = 512 * 1024;
/// 单次返回的违规条目上限:超出时同样置 `truncated`,避免列表被静默截断。
const MAX_VIOLATIONS: usize = 400;

static HEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"#[0-9a-fA-F]{3,8}\b").expect("hex 正则"));
static FUNC_COLOR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:rgba?|hsla?)\s*\(").expect("颜色函数正则"));
static TOKEN_DEF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"--[\w-]+\s*:").expect("令牌定义正则"));
static VAR_REF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"var\(--").expect("var 正则"));
static FONT_SIZE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)font-size\s*:\s*([^;]+)").expect("字号正则"));
static SPACING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[;\s])(margin|padding|gap|row-gap|column-gap)(?:-[a-z]+)?\s*:\s*([^;]+)")
        .expect("间距正则")
});
static RADIUS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)border-radius\s*:\s*([^;]+)").expect("圆角正则"));
static LITERAL_SIZE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(\d+(?:\.\d+)?)(px|rem)").expect("尺寸正则"));

#[derive(Debug, Clone, Serialize)]
pub struct TokenViolation {
    pub file: String,
    pub line: usize,
    /// color / font-size / spacing / radius
    pub kind: String,
    pub value: String,
    pub snippet: String,
    pub hint: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AuditReport {
    pub root: String,
    pub files_scanned: usize,
    pub violations: Vec<TokenViolation>,
    pub summary: BTreeMap<String, usize>,
    /// 静态关键词判断的四态缺口(仅提示,运行时以真实页面为准)
    pub missing_states: Vec<String>,
    /// 超过扫描上限时置 true,提醒分批审计
    pub truncated: bool,
}

fn hint_for(kind: &str) -> &'static str {
    match kind {
        "color" => "改用颜色令牌 var(--color-…),令牌只在 :root 定义",
        "font-size" => "改用字号令牌 var(--text-…)",
        "spacing" => "改用间距令牌 var(--space-…)",
        "radius" => "改用圆角令牌 var(--radius-…)",
        _ => "改用设计令牌",
    }
}

fn strip_comment(line: &str, in_comment: bool) -> (String, bool) {
    let mut text = line.to_string();
    let mut open = in_comment;
    loop {
        if open {
            let Some(end) = text.find("*/") else {
                return (String::new(), true);
            };
            text = text[end + 2..].to_string();
            open = false;
            continue;
        }
        let Some(start) = text.find("/*") else {
            return (text, false);
        };
        match text[start + 2..].find("*/") {
            Some(rel) => text = format!("{}{}", &text[..start], &text[start + 2 + rel + 2..]),
            None => {
                text.truncate(start);
                open = true;
            }
        }
    }
}

/// 是否有超过阈值的字面尺寸(px/rem);var() 与 em/% 不报。
fn literal_size(value: &str, min_px: f64) -> Option<String> {
    if VAR_REF.is_match(value) {
        return None;
    }
    for cap in LITERAL_SIZE.captures_iter(value) {
        let n: f64 = cap[1].parse().ok()?;
        let scale = if cap[2].eq_ignore_ascii_case("rem") {
            16.0
        } else {
            1.0
        };
        if n * scale >= min_px {
            return Some(cap[0].to_string());
        }
    }
    None
}

/// 扫描一份 CSS 文本。
pub fn scan_css(file: &str, css: &str) -> Vec<TokenViolation> {
    let mut out = Vec::new();
    let mut in_comment = false;
    for (i, raw) in css.lines().enumerate() {
        let (line, next) = strip_comment(raw, in_comment);
        in_comment = next;
        if line.trim().is_empty() {
            continue;
        }
        let snippet: String = line.trim().chars().take(80).collect();
        let is_token_def = TOKEN_DEF.is_match(&line);
        let has_var = VAR_REF.is_match(&line);
        let mut push = |kind: &str, value: String| {
            out.push(TokenViolation {
                file: file.to_string(),
                line: i + 1,
                kind: kind.to_string(),
                value,
                snippet: snippet.clone(),
                hint: hint_for(kind).to_string(),
            });
        };

        if !is_token_def && !has_var {
            if let Some(m) = HEX.find(&line) {
                push("color", m.as_str().to_string());
            } else if let Some(m) = FUNC_COLOR.find(&line) {
                push("color", m.as_str().to_string());
            }
        }
        if let Some(cap) = FONT_SIZE.captures(&line)
            && let Some(hit) = literal_size(&cap[1], 4.0)
        {
            push("font-size", hit);
        }
        for cap in SPACING.captures_iter(&line) {
            if let Some(hit) = literal_size(&cap[2], 4.0) {
                push("spacing", hit);
            }
        }
        if let Some(cap) = RADIUS.captures(&line) {
            let v = cap[1].trim();
            if !VAR_REF.is_match(v) && !matches!(v, "0" | "0px" | "0rem" | "0%" | "50%") {
                push("radius", v.chars().take(24).collect());
            }
        }
    }
    out
}

/// 目录级审计:只读 CSS 与常见组件源码,超过上限时截断并标记。
pub fn audit_dir(root: &Path) -> AuditReport {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut truncated = false;
    walk(root, &mut files, &mut truncated);
    let mut violations = Vec::new();
    let mut missing_states = Vec::new();
    let mut css_count = 0usize;

    for file in &files {
        let rel =
            crate::fs::paths::rel_of(root, file).unwrap_or_else(|_| file.display().to_string());
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        let ext = file
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(ext.as_str(), "css" | "scss" | "less") {
            css_count += 1;
            violations.extend(scan_css(&rel, &text));
        } else if matches!(
            ext.as_str(),
            "tsx" | "jsx" | "vue" | "svelte" | "html" | "htm"
        ) {
            missing_states.extend(scan_states(&rel, &text));
        }
    }

    let mut summary: BTreeMap<String, usize> = BTreeMap::new();
    summary.insert("total".into(), violations.len());
    for v in &violations {
        *summary.entry(v.kind.clone()).or_insert(0) += 1;
    }
    if violations.len() > MAX_VIOLATIONS {
        truncated = true;
    }
    violations.truncate(MAX_VIOLATIONS);
    missing_states.truncate(40);
    AuditReport {
        root: root.display().to_string(),
        files_scanned: css_count,
        violations,
        summary,
        missing_states,
        truncated,
    }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, truncated: &mut bool) {
    walk_at(dir, out, truncated, 0);
}

/// 目录深度上限:防止符号链接 / junction 造成环导致无限递归。
fn walk_at(dir: &Path, out: &mut Vec<PathBuf>, truncated: &mut bool, depth: u8) {
    if out.len() >= MAX_FILES {
        *truncated = true;
        return;
    }
    if depth > 12 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if SKIP_DIRS.contains(&name.as_str()) || name.starts_with('.') {
                continue;
            }
            walk_at(&path, out, truncated, depth + 1);
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(
            ext.as_str(),
            "css" | "scss" | "less" | "tsx" | "jsx" | "vue" | "svelte" | "html" | "htm"
        ) {
            continue;
        }
        if std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) > MAX_FILE_BYTES {
            continue;
        }
        out.push(path);
        if out.len() >= MAX_FILES {
            *truncated = true;
            return;
        }
    }
}

/// 四态关键词检查:只对像 UI 的文件生效,避免把工具函数误判成页面。
fn scan_states(file: &str, text: &str) -> Vec<String> {
    let looks_ui = text.contains("className")
        || text.contains("class=")
        || text.contains("<div")
        || text.contains("<main")
        || text.contains("template");
    if !looks_ui {
        return Vec::new();
    }
    let lower = text.to_lowercase();
    let checks = [
        (
            "加载态",
            ["加载", "loading", "skeleton", "spinner"].as_slice(),
        ),
        (
            "错误态",
            ["错误", "失败", "error", "retry", "重试"].as_slice(),
        ),
        (
            "空态",
            ["暂无", "没有数据", "空状态", "empty", "no data", "nothing"].as_slice(),
        ),
    ];
    let mut out = Vec::new();
    for (label, keys) in checks {
        if !keys.iter().any(|k| lower.contains(k)) {
            out.push(format!("{file}: 缺少{label}入口(静态关键词未命中)"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_hardcoded_values_but_not_tokens() {
        let css = ":root { --brand: #123456; }\n\
                   .a { color: #ff0000; font-size: 18px; padding: 12px; border-radius: 8px; }\n\
                   .b { color: var(--brand); padding: 1px; border-radius: 50%; }\n";
        let v = scan_css("a.css", css);
        assert_eq!(v.iter().filter(|x| x.kind == "color").count(), 1);
        assert_eq!(v.iter().filter(|x| x.kind == "font-size").count(), 1);
        assert_eq!(v.iter().filter(|x| x.kind == "spacing").count(), 1);
        assert_eq!(v.iter().filter(|x| x.kind == "radius").count(), 1);
    }

    #[test]
    fn ignores_comments() {
        let v = scan_css("a.css", "/* color: #fff; */\n.a { margin: 1px; }");
        assert!(v.is_empty(), "{v:?}");
    }

    #[test]
    fn ignores_multiple_comments_on_one_line() {
        let v = scan_css("a.css", ".a { /* #111 */ margin: 1px; /* #222 */ }");
        assert!(v.is_empty(), "{v:?}");
    }

    #[test]
    fn flags_missing_states_for_ui_files() {
        let out = scan_states(
            "App.tsx",
            "export const A=()=><div className='x'>暂无数据</div>;",
        );
        assert!(out.iter().any(|s| s.contains("加载态")));
        assert!(out.iter().any(|s| s.contains("错误态")));
        assert!(!out.iter().any(|s| s.contains("空态")));
        assert!(scan_states("util.ts", "export const sum = (a:number)=>a;").is_empty());
    }
}
