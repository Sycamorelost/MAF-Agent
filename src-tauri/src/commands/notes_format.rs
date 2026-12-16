//! 笔记纯格式助手：目录、标签序列化、摘要、front-matter 解析与渲染。
//!
//! 从 `commands/notes.rs` 拆出（该文件已到 400 行上限）；不含 DB 与命令逻辑。

use std::path::PathBuf;

use crate::db;

use super::NoteFrontmatter;

/// 笔记目录:`<repo>/data/notes`。
pub(crate) fn notes_dir() -> PathBuf {
    db::data_dir().join("notes")
}

/// 标签序列化(逗号分隔,存储友好)。
pub(crate) fn tags_to_db(tags: &[String]) -> String {
    tags.iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(",")
}

/// 正文摘要:剥掉 Markdown 结构符号,跳过表格分隔行,取前 120 字符并折叠换行。
pub(crate) fn excerpt_of(body: &str) -> String {
    let mut out = String::new();
    for raw in body.lines() {
        let mut line = raw.trim();
        // 标题/引用标记(可叠加,如 "> ## ")
        loop {
            let l = line.trim_start_matches(['#', '>']).trim_start();
            if l.len() == line.len() {
                break;
            }
            line = l;
        }
        // 列表标记
        for m in ["- ", "* ", "+ "] {
            if let Some(rest) = line.strip_prefix(m) {
                line = rest.trim_start();
                break;
            }
        }
        if line.is_empty() {
            continue;
        }
        // 表格行:竖线折成空格;分隔行(| --- | :-: |)整行跳过
        if line.starts_with('|') {
            let cells: Vec<&str> = line
                .split('|')
                .map(|c| c.trim())
                .filter(|c| !c.is_empty())
                .collect();
            if !cells.is_empty()
                && cells
                    .iter()
                    .all(|c| c.chars().all(|ch| ch == '-' || ch == ':'))
            {
                continue;
            }
            out.push_str(&cells.join(" "));
        } else {
            out.push_str(line);
        }
        if out.chars().count() >= 120 {
            break;
        }
        out.push(' ');
    }
    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(120).collect()
}

/// 解析 md 文本 → (front-matter, body)。无 front-matter 时给默认元数据。
pub(crate) fn parse_note(text: &str) -> (NoteFrontmatter, String) {
    let t = text.trim_start_matches('\u{feff}');
    if !t.starts_with("---") {
        return (NoteFrontmatter::default(), text.to_string());
    }
    let rest = &t[3..];
    let Some(end) = rest.find("\n---") else {
        return (NoteFrontmatter::default(), text.to_string());
    };
    let fm: NoteFrontmatter = serde_yaml::from_str(&rest[..end]).unwrap_or_default();
    // render_note 末尾固定追加一个 `\n`,这里去掉落盘格式引入的尾随换行,
    // 保证 save→get 往返严格相等(FUNC-4 修复)。
    let body = rest[end + 4..]
        .trim_start_matches(['\r', '\n'])
        .trim_end_matches(['\r', '\n'])
        .to_string();
    (fm, body)
}

/// 序列化 front-matter + body 为完整 md 文本。
pub(crate) fn render_note(fm: &NoteFrontmatter, body: &str) -> String {
    let yaml = serde_yaml::to_string(fm).unwrap_or_default();
    let yaml = yaml.trim_end();
    let yaml = yaml.strip_suffix("---").unwrap_or(yaml).trim_end();
    format!("---\n{}\n---\n\n{}\n", yaml, body.trim_start().trim_end())
}
