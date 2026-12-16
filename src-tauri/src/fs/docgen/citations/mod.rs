//! CSL-JSON 数据模型、顺序编码和 Nature / GB/T 7714 渲染。
//!
//! 本模块只实现两套内置样式，不引入完整 citeproc 引擎；正文采用 Pandoc 常见的
//! `[@key]` / `[@a; @b]` 写法，编号按首次引用顺序确定。

mod apa;
mod import;
mod model;
mod render;

#[cfg(test)]
mod tests;

pub use import::{fetch_dois, parse_bibtex};
pub use model::CslItem;

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::markdown::{self, Block};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CitationStyle {
    #[default]
    Auto,
    None,
    Gb7714,
    Nature,
    /// 作者-年份（APA 第 7 版风格），正文用 `(Smith, 2020)`，文献表按作者字母序。
    Apa,
}

impl CitationStyle {
    pub fn parse(raw: Option<&str>) -> Result<Self, String> {
        match raw
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("auto")
        {
            "auto" => Ok(Self::Auto),
            "none" => Ok(Self::None),
            "gb7714" => Ok(Self::Gb7714),
            "nature" => Ok(Self::Nature),
            "apa" => Ok(Self::Apa),
            other => Err(format!(
                "citation_style 仅支持 auto / none / gb7714 / nature / apa，收到 `{other}`"
            )),
        }
    }
}

/// 第二遍引用解析：交叉引用已处理完毕，这里只处理文献 key 和数字引用。
pub fn transform(
    blocks: &[Block],
    items: &[CslItem],
    style: CitationStyle,
) -> (Vec<Block>, Vec<String>) {
    if style == CitationStyle::None {
        return (blocks.to_vec(), Vec::new());
    }
    let mut warnings = Vec::new();
    // 内联 references 中的键参与编号与渲染。
    let resolved = items.to_vec();
    let items: &[CslItem] = &resolved;
    let mut by_id = HashMap::new();
    for item in items {
        let id = item.id.trim();
        if id.is_empty() {
            warnings.push("CSL-JSON 中存在空 id 的文献，已跳过".into());
        } else if by_id.insert(id.to_string(), item).is_some() {
            warnings.push(format!("CSL-JSON 文献 id `{id}` 重复，已保留最后一条"));
        }
    }
    let mut order = Vec::new();
    let mut seen = HashSet::new();
    if !by_id.is_empty() {
        for block in blocks.iter().filter(|b| !matches!(b, Block::Reference(_))) {
            visit_text(block, &mut |text| {
                for group in groups(text) {
                    for key in group.keys {
                        if by_id.contains_key(&key) && seen.insert(key.clone()) {
                            order.push(key);
                        }
                    }
                }
            });
        }
        for item in items {
            let id = item.id.trim();
            if by_id.contains_key(id) && seen.insert(id.to_string()) {
                order.push(id.to_string());
            }
        }
    }
    if style == CitationStyle::Apa {
        // APA 文献表按「首作者 + 年份」字母序，而不是正文出现顺序。
        order.sort_by_key(|id| by_id.get(id).map(|item| apa_sort_key(item)));
    }
    let numbers: HashMap<String, usize> = order
        .iter()
        .enumerate()
        .map(|(idx, id)| (id.clone(), idx + 1))
        .collect();
    let mut out = blocks.to_vec();
    for block in out.iter_mut().filter(|b| !matches!(b, Block::Reference(_))) {
        map_text(block, &mut |text| {
            replace_citations(text, &by_id, &numbers, style, &mut warnings)
        });
    }
    if !order.is_empty() {
        let refs: Vec<Block> = order
            .iter()
            .filter_map(|id| by_id.get(id))
            .enumerate()
            .map(|(idx, item)| Block::Reference(render::render(item, idx + 1, style)))
            .collect();
        replace_reference_list(&mut out, refs);
    } else if matches!(style, CitationStyle::Nature | CitationStyle::Apa) {
        for block in &mut out {
            if let Block::Reference(text) = block {
                *text = strip_numeric_prefix(text);
            }
        }
    }
    (out, warnings)
}

struct Group {
    start: usize,
    end: usize,
    keys: Vec<String>,
    numeric: bool,
}

fn groups(text: &str) -> Vec<Group> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] != '[' {
            i += 1;
            continue;
        }
        let Some(end) = (i + 1..chars.len()).find(|&j| chars[j] == ']') else {
            break;
        };
        let inner: String = chars[i + 1..end].iter().collect();
        let keys = citation_keys(&inner);
        let numeric = !keys.is_empty() || is_numeric_group(&inner);
        if numeric {
            out.push(Group {
                start: i,
                end: end + 1,
                keys,
                numeric: is_numeric_group(&inner),
            });
        }
        i = end + 1;
    }
    out
}

fn citation_keys(inner: &str) -> Vec<String> {
    let mut keys = Vec::new();
    for piece in inner.split([';', ',', ' ', '\t']) {
        let Some(at) = piece.rfind('@') else { continue };
        let key = piece[at + 1..].trim_matches(|c: char| matches!(c, '.' | ':' | ')' | '}'));
        if !key.is_empty() {
            keys.push(key.to_string());
        }
    }
    keys
}

fn is_numeric_group(inner: &str) -> bool {
    !inner.trim().is_empty()
        && inner.chars().any(|c| c.is_ascii_digit())
        && inner
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ',' | ';' | '-' | '–' | ' '))
}

fn replace_citations(
    text: &str,
    by_id: &HashMap<String, &CslItem>,
    numbers: &HashMap<String, usize>,
    style: CitationStyle,
    warnings: &mut Vec<String>,
) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut cursor = 0usize;
    for group in groups(text) {
        out.extend(&chars[cursor..group.start]);
        let original: String = chars[group.start..group.end].iter().collect();
        if style == CitationStyle::Apa {
            // 纯数字组在作者-年份制里不是引用，原样保留。
            if group.numeric {
                out.push_str(&original);
                cursor = group.end;
                continue;
            }
            let mut parts = Vec::new();
            let mut unknown = Vec::new();
            for key in group.keys {
                match by_id.get(&key) {
                    Some(item) => parts.push(apa::inline(item)),
                    None => unknown.push(key),
                }
            }
            if unknown.is_empty() && !parts.is_empty() {
                out.push_str(&format!("({})", parts.join("; ")));
            } else {
                for key in unknown {
                    warnings.push(format!(
                        "正文引用了未提供 CSL-JSON 数据的文献 `{key}`，已保留原文"
                    ));
                }
                out.push_str(&original);
            }
            cursor = group.end;
            continue;
        }
        let mut values = Vec::new();
        let mut unknown = Vec::new();
        if group.numeric {
            let inner: String = chars[group.start + 1..group.end - 1].iter().collect();
            out.push_str(&citation_text(&inner, style));
            cursor = group.end;
            continue;
        }
        for key in group.keys {
            if let Some(number) = numbers.get(&key) {
                values.push(*number);
            } else if !by_id.is_empty() {
                unknown.push(key);
            }
        }
        if unknown.is_empty() && !values.is_empty() {
            values.sort_unstable();
            values.dedup();
            out.push_str(&citation_text(&compress(&values), style));
        } else {
            for key in unknown {
                warnings.push(format!(
                    "正文引用了未提供 CSL-JSON 数据的文献 `{key}`，已保留原文"
                ));
            }
            out.push_str(&original);
        }
        cursor = group.end;
    }
    out.extend(&chars[cursor..]);
    out
}

fn citation_text(value: &str, style: CitationStyle) -> String {
    match style {
        CitationStyle::Nature => format!("[[CITATION:{}]]", value.replace(' ', "")),
        _ => format!("[{}]", value.replace('-', "–")),
    }
}

/// APA 文献表排序键：首作者（机构取 literal）+ 年份。
fn apa_sort_key(item: &CslItem) -> (String, u32) {
    let first = item
        .author
        .first()
        .map(|n| {
            if !n.literal.trim().is_empty() {
                n.literal.trim().to_string()
            } else {
                n.family.trim().to_string()
            }
        })
        .unwrap_or_default();
    (first.to_lowercase(), item.year().unwrap_or(0))
}

fn compress(values: &[usize]) -> String {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < values.len() {
        let start = values[i];
        let mut end = start;
        while i + 1 < values.len() && values[i + 1] == end + 1 {
            i += 1;
            end = values[i];
        }
        out.push(if end > start {
            format!("{start}–{end}")
        } else {
            start.to_string()
        });
        i += 1;
    }
    out.join(",")
}

fn strip_numeric_prefix(text: &str) -> String {
    let t = text.trim_start();
    if !t.starts_with('[') {
        return text.to_string();
    }
    let Some(end) = t.find(']') else {
        return text.to_string();
    };
    if t[1..end].chars().all(|c| c.is_ascii_digit()) {
        format!("{}. {}", &t[1..end], t[end + 1..].trim_start())
    } else {
        text.to_string()
    }
}

fn replace_reference_list(blocks: &mut Vec<Block>, refs: Vec<Block>) {
    if let Some(heading) = blocks.iter().position(
        |b| matches!(b, Block::Heading { text, .. } if markdown::is_reference_heading(text)),
    ) {
        let mut end = heading + 1;
        while end < blocks.len() && matches!(blocks[end], Block::Reference(_)) {
            end += 1;
        }
        blocks.splice(heading + 1..end, refs);
    } else {
        blocks.push(Block::Heading {
            level: 2,
            text: "References".into(),
        });
        blocks.extend(refs);
    }
}

fn visit_text(block: &Block, f: &mut impl FnMut(&str)) {
    match block {
        Block::Heading { text, .. }
        | Block::Paragraph(text)
        | Block::Quote(text)
        | Block::Caption(text)
        | Block::Abstract(text)
        | Block::Keywords(text) => f(text),
        Block::List { items, .. } => {
            for item in items {
                f(&item.text);
            }
        }
        Block::Table {
            caption,
            header,
            rows,
            ..
        } => {
            if let Some(text) = caption {
                f(text);
            }
            for cell in header.iter().chain(rows.iter().flatten()) {
                f(cell);
            }
        }
        Block::Image { alt, .. } => f(alt),
        _ => {}
    }
}

fn map_text(block: &mut Block, f: &mut impl FnMut(&str) -> String) {
    match block {
        Block::Heading { text, .. }
        | Block::Paragraph(text)
        | Block::Quote(text)
        | Block::Caption(text)
        | Block::Abstract(text)
        | Block::Keywords(text) => *text = f(text),
        Block::List { items, .. } => {
            for item in items {
                item.text = f(&item.text);
            }
        }
        Block::Table {
            caption,
            header,
            rows,
            ..
        } => {
            if let Some(text) = caption {
                *text = f(text);
            }
            for cell in header.iter_mut().chain(rows.iter_mut().flatten()) {
                *cell = f(cell);
            }
        }
        Block::Image { alt, .. } => *alt = f(alt),
        _ => {}
    }
}
