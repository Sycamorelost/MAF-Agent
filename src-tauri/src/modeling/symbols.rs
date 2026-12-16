//! 符号表审计（S1-5）。
//!
//! 三件事，都只做机械判定：
//! 1. 符号说明小节必须有表格，每个符号必须写单位（无量纲要显式写「无量纲」）；
//! 2. 表里的符号必须在正文其他地方真的用到；
//! 3. 正文里**纯文本**等式两侧的量纲指数向量必须一致。
//!
//! 量纲代数在 `dimension`，单位表在 `units`；认不出的单位一律计入「无法判定」，
//! 不会假装通过。

use std::collections::{BTreeSet, HashMap};

use super::Issue;
use super::dimension::{Dim, Parser, render_dim, tokenize};
use super::units::unit_dim;

/// 符号表一行。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SymbolRow {
    pub(crate) symbol: String,
    pub(crate) meaning: String,
    pub(crate) unit: String,
    pub(crate) line: usize,
}

#[derive(Debug, Default)]
pub(crate) struct SymbolAudit {
    pub(crate) rows: Vec<SymbolRow>,
    pub(crate) issues: Vec<Issue>,
    /// 真正比对过量纲的等式条数。
    pub(crate) checked_equations: usize,
    /// 因单位/符号无法解析而跳过的等式条数。
    pub(crate) skipped_equations: usize,
}

fn is_heading(line: &str) -> bool {
    line.trim_start().starts_with('#')
}

/// 定位符号说明小节：优先「符号说明/符号表」，退回任何含「符号」的标题。
fn symbol_section(text: &str) -> Option<(usize, usize)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut fallback: Option<usize> = None;
    for (idx, line) in lines.iter().enumerate() {
        if !is_heading(line) {
            continue;
        }
        if line.contains('符') && line.contains('号') {
            if line.contains("说明") || line.contains('表') {
                return Some((idx, section_end(&lines, idx)));
            }
            fallback.get_or_insert(idx);
        }
    }
    fallback.map(|idx| (idx, section_end(&lines, idx)))
}

fn section_end(lines: &[&str], start: usize) -> usize {
    (start + 1..lines.len())
        .find(|&i| is_heading(lines[i]))
        .unwrap_or(lines.len())
}

/// 解析表格行：`| 符号 | 含义 | 单位 |`。
fn parse_rows(lines: &[&str], range: (usize, usize)) -> (Vec<SymbolRow>, Option<usize>) {
    let mut unit_col: Option<usize> = None;
    let mut rows = Vec::new();
    let mut header_seen = false;
    for (idx, line) in lines.iter().enumerate().take(range.1).skip(range.0 + 1) {
        let trimmed = line.trim();
        if !trimmed.starts_with('|') {
            continue;
        }
        let cells: Vec<String> = trimmed
            .trim_matches('|')
            .split('|')
            .map(|c| c.replace(['`', '*', '$'], "").trim().to_string())
            .collect();
        if cells.iter().all(|c| {
            c.chars()
                .all(|ch| ch == '-' || ch == ':' || ch.is_whitespace())
        }) {
            continue;
        }
        if !header_seen {
            unit_col = cells
                .iter()
                .position(|c| c.contains("单位") || c.contains("量纲"));
            header_seen = true;
            continue;
        }
        let symbol = cells.first().cloned().unwrap_or_default();
        if symbol.is_empty() {
            continue;
        }
        let unit = unit_col
            .and_then(|i| cells.get(i).cloned())
            .unwrap_or_default();
        let meaning = cells
            .get(1)
            .cloned()
            .filter(|_| unit_col != Some(1))
            .unwrap_or_default();
        rows.push(SymbolRow {
            symbol,
            meaning,
            unit,
            line: idx + 1,
        });
    }
    (rows, unit_col)
}

/// 纯文本等式：`v = s / t`。含 LaTeX 命令、行内公式标记的整行跳过。
fn equations(text: &str, skip: (usize, usize)) -> Vec<(usize, String, String)> {
    let mut out = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        if idx >= skip.0 && idx < skip.1 {
            continue;
        }
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('|') {
            continue;
        }
        if line.contains('\\') || line.contains('$') || line.starts_with("```") {
            continue;
        }
        let Some((lhs, rhs)) = line.split_once('=') else {
            continue;
        };
        let lhs = lhs.trim().trim_start_matches(['-', '*', ' ']).trim();
        let rhs = rhs.trim();
        if !valid_name(lhs) || rhs.is_empty() || rhs.chars().count() > 80 {
            continue;
        }
        let rhs_clean: String = rhs
            .chars()
            .filter(|c| !matches!(c, '。' | '，' | ',' | ';' | '；' | ':'))
            .collect();
        if rhs_clean.starts_with(['=', '>', '<']) {
            continue;
        }
        // 右式只接受纯 ASCII 算式：带中文的句子不是等式，不能拿来判量纲。
        if !rhs_clean.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(
                    c,
                    '+' | '-' | '*' | '/' | '·' | '^' | '(' | ')' | '.' | '_' | ' ' | '%'
                )
        }) {
            continue;
        }
        out.push((idx + 1, lhs.to_string(), rhs_clean));
    }
    out
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_alphabetic() => {}
        _ => return false,
    }
    chars.all(|c| c.is_alphanumeric() || c == '_')
}

/// 审计正文：符号表完整性 + 量纲一致性 + 假设引用。
pub(crate) fn audit(text: &str) -> SymbolAudit {
    let mut out = SymbolAudit::default();
    let Some(range) = symbol_section(text) else {
        out.issues.push(Issue::error(
            "symbol",
            "缺少「符号说明」小节：建模文体必须有符号表（符号/含义/单位）",
        ));
        out.issues.extend(assumption_issues(text));
        return out;
    };
    let (rows, unit_col) = parse_rows(&text.lines().collect::<Vec<_>>(), range);
    if rows.is_empty() {
        out.issues.push(Issue::error(
            "symbol",
            "符号说明缺少表格（至少一行符号定义）",
        ));
        out.issues.extend(assumption_issues(text));
        return out;
    }
    if unit_col.is_none() {
        out.issues.push(Issue::warn(
            "symbol",
            "符号表缺少「单位」列，无法做量纲一致性检查",
        ));
    }

    // 正文使用检查：去掉符号小节后，符号需再出现一次。
    let lines: Vec<&str> = text.lines().collect();
    let outside = format!(
        "{}\n{}",
        lines[..range.0].join("\n"),
        lines[range.1..].join("\n")
    );
    let mut missing: Vec<String> = Vec::new();
    let mut dims: HashMap<String, Dim> = HashMap::new();
    for row in &rows {
        if !outside.contains(&row.symbol) {
            missing.push(row.symbol.clone());
        }
        if row.unit.trim().is_empty() {
            out.issues.push(
                Issue::error(
                    "symbol",
                    format!("符号 {} 未标注单位（无量纲请显式写「无量纲」）", row.symbol),
                )
                .at(row.line),
            );
            continue;
        }
        match unit_dim(&row.unit) {
            Some(d) => {
                dims.insert(row.symbol.to_ascii_lowercase(), d);
            }
            None => out.issues.push(
                Issue::warn(
                    "symbol",
                    format!(
                        "符号 {} 的单位「{}」无法解析，量纲检查将跳过它",
                        row.symbol, row.unit
                    ),
                )
                .at(row.line),
            ),
        }
    }
    if !missing.is_empty() {
        out.issues.push(Issue::error(
            "symbol",
            format!(
                "符号未在正文使用：{}（定义了却不用，等价于符号表失真）",
                missing.join("、")
            ),
        ));
    }

    // 量纲一致性：只比对左右两侧都能解析出量纲的等式。
    for (line, lhs, rhs) in equations(text, range) {
        let Some(lhs_dim) = dims.get(&lhs.to_ascii_lowercase()).copied() else {
            continue;
        };
        let Some(tokens) = tokenize(&rhs) else {
            out.skipped_equations += 1;
            continue;
        };
        let mut parser = Parser {
            tokens,
            pos: 0,
            lookup: Some(&dims),
        };
        match parser.parse_expr() {
            Ok(rhs_dim) if parser.pos == parser.tokens.len() => {
                if rhs_dim == lhs_dim {
                    out.checked_equations += 1;
                } else {
                    out.issues.push(
                        Issue::error(
                            "dimension",
                            format!(
                                "量纲不一致：{lhs} 是 {}，右式算出来是 {}",
                                render_dim(lhs_dim),
                                render_dim(rhs_dim)
                            ),
                        )
                        .at(line),
                    );
                }
            }
            Ok(_) | Err(_) => out.skipped_equations += 1,
        }
    }
    out.issues.extend(assumption_issues(text));
    out.rows = rows;
    out
}

/// 假设条目与正文「假设 n」引用必须对得上。
fn assumption_issues(text: &str) -> Vec<Issue> {
    let lines: Vec<&str> = text.lines().collect();
    let Some(start) = lines
        .iter()
        .position(|l| is_heading(l) && l.contains('假') && l.contains('设'))
    else {
        return vec![Issue::warn(
            "assumption",
            "缺少「模型假设」小节：每条假设都应当可检验、可推翻",
        )];
    };
    let end = section_end(&lines, start);
    let mut count = 0usize;
    for line in &lines[start + 1..end] {
        let trimmed = line.trim_start();
        let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty()
            && trimmed[digits.len()..]
                .chars()
                .next()
                .is_some_and(|c| matches!(c, '.' | '、' | ')' | '）'))
        {
            count += 1;
        }
    }
    if count == 0 {
        return vec![Issue::warn(
            "assumption",
            "「模型假设」小节没有编号条目（建议用 1. 2. 3. 编号，便于正文引用）",
        )];
    }
    let mut issues = Vec::new();
    let outside = format!("{}\n{}", lines[..start].join("\n"), lines[end..].join("\n"));
    let mut referenced = BTreeSet::new();
    for (idx, line) in outside.lines().enumerate() {
        let mut rest = line;
        while let Some(pos) = rest.find("假设") {
            let tail = &rest[pos + "假设".len()..];
            let digits: String = tail
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(n) = digits.parse::<usize>()
                && n > 0
            {
                referenced.insert(n);
                if n > count {
                    issues.push(
                        Issue::error(
                            "assumption",
                            format!("引用了不存在的假设 {n}（模型假设共 {count} 条）"),
                        )
                        .at(idx + 1),
                    );
                }
            }
            rest = &tail[digits.len().min(tail.len())..];
            if rest.is_empty() {
                break;
            }
        }
    }
    if referenced.is_empty() {
        issues.push(Issue::warn(
            "assumption",
            format!("模型给出 {count} 条假设，但正文没有「假设 n」引用"),
        ));
    }
    issues
}
