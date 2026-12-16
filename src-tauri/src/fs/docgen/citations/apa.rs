//! APA（第 7 版）作者-年份风格：正文 `(Smith, 2020)`，文献表按作者字母序、无编号。
//!
//! 只覆盖本仓已支持的常见类型；其余类型退回「作者 (年). 标题. 出处」的通用形。

use super::model::{CslItem, CslName};

/// 文献表条目（不含序号/编号）。`number` 仅用于与其它风格保持调用一致。
pub(super) fn render(item: &CslItem) -> String {
    let authors = authors_apa(&item.author);
    let year = item
        .year()
        .map(|y| y.to_string())
        .unwrap_or_else(|| "n.d.".into());
    let title = clean(&item.title);
    let kind = item.kind.trim().to_ascii_lowercase();
    let tail = match kind.as_str() {
        "article-journal" | "article-magazine" | "article-newspaper" | "article" => {
            let journal = if item.journal().trim().is_empty() {
                String::new()
            } else {
                format!(" *{}*", item.journal().trim())
            };
            let volume = if item.volume.trim().is_empty() {
                String::new()
            } else {
                format!(", **{}**", item.volume.trim())
            };
            let issue = if item.issue.trim().is_empty() {
                String::new()
            } else {
                format!("({})", item.issue.trim())
            };
            let pages = if item.page.trim().is_empty() {
                String::new()
            } else {
                format!(", {}", pages(&item.page))
            };
            format!("{journal}{volume}{issue}{pages}.")
        }
        "book" => {
            let edition = if item.edition.trim().is_empty() {
                String::new()
            } else {
                format!(" ({} ed.)", item.edition.trim())
            };
            format!(" {}{}.", publisher(item), edition)
        }
        "chapter" | "paper-conference" => {
            let book = if item.container_title.trim().is_empty() {
                item.event.trim()
            } else {
                item.container_title.trim()
            };
            let pages = if item.page.trim().is_empty() {
                String::new()
            } else {
                format!(" (pp. {})", pages(&item.page))
            };
            format!(" In *{book}*{pages}. {}.", publisher(item))
        }
        "thesis" => format!(
            " [{} dissertation, {}].",
            if item.genre.trim().is_empty() {
                "Doctoral"
            } else {
                item.genre.trim()
            },
            institution(item)
        ),
        "report" => format!(" {}.", institution(item)),
        "manuscript" | "preprint" | "article-preprint" => String::new(),
        _ => {
            let place = if item.container_title.trim().is_empty() {
                String::new()
            } else {
                format!(" {}", item.container_title.trim())
            };
            format!("{place}.")
        }
    };
    let body = if authors.is_empty() {
        format!("{title}. ({year}).{tail}")
    } else if matches!(kind.as_str(), "book" | "report") {
        format!("{authors} ({year}). *{title}*.{tail}")
    } else {
        format!("{authors} ({year}). {title}.{tail}")
    };
    let locator = if item.doi.trim().is_empty() {
        let url = item.url.trim();
        if url.is_empty() {
            String::new()
        } else {
            format!(" {url}")
        }
    } else {
        format!(" https://doi.org/{}", item.doi.trim())
    };
    format!("{}{}", body.trim_end(), locator)
}

/// 正文行内引用：`(Smith, 2020)` / `(Smith & Doe, 2020)` / `(Smith et al., 2020)`。
pub(super) fn inline(item: &CslItem) -> String {
    let names: Vec<String> = item
        .author
        .iter()
        .map(|n| {
            if !n.literal.trim().is_empty() {
                n.literal.trim().to_string()
            } else {
                n.family.trim().to_string()
            }
        })
        .filter(|n| !n.is_empty())
        .collect();
    let who = match names.len() {
        0 => item
            .title
            .split_whitespace()
            .next()
            .unwrap_or("Unknown")
            .to_string(),
        1 => names[0].clone(),
        2 => format!("{} & {}", names[0], names[1]),
        _ => format!("{} et al.", names[0]),
    };
    match item.year() {
        Some(year) => format!("{who}, {year}"),
        None => format!("{who}, n.d."),
    }
}

fn authors_apa(names: &[CslName]) -> String {
    let formatted: Vec<String> = names.iter().take(20).map(name_apa).collect();
    match formatted.len() {
        0 => String::new(),
        1 => formatted[0].clone(),
        n => format!("{}, & {}", formatted[..n - 1].join(", "), formatted[n - 1]),
    }
}

fn name_apa(name: &CslName) -> String {
    let family = clean(&name.family);
    let given = clean(&name.given);
    if !name.literal.trim().is_empty() || has_han(&family) || has_han(&given) {
        let literal = clean(&name.literal);
        if !literal.is_empty() {
            return literal;
        }
        return format!("{family}{given}");
    }
    let initials: Vec<String> = given
        .split(|c: char| c.is_whitespace() || c == '-' || c == '.')
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.chars().next())
        .map(|c| format!("{}.", c.to_ascii_uppercase()))
        .collect();
    if initials.is_empty() {
        family
    } else if family.is_empty() {
        initials.join(" ")
    } else {
        format!("{family}, {}", initials.join(" "))
    }
}

fn publisher(item: &CslItem) -> String {
    let value = if item.publisher.trim().is_empty() {
        item.institution.trim()
    } else {
        item.publisher.trim()
    };
    if value.is_empty() {
        "Publisher".into()
    } else {
        value.to_string()
    }
}

fn institution(item: &CslItem) -> String {
    let value = if item.institution.trim().is_empty() {
        item.publisher.trim()
    } else {
        item.institution.trim()
    };
    if value.is_empty() {
        "Institution".into()
    } else {
        value.to_string()
    }
}

fn pages(value: &str) -> String {
    value.trim().replace('-', "–")
}

fn clean(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn has_han(value: &str) -> bool {
    value
        .chars()
        .any(|c| matches!(c as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::docgen::citations::model::CslDate;

    fn name(family: &str, given: &str) -> CslName {
        CslName {
            family: family.into(),
            given: given.into(),
            literal: String::new(),
        }
    }

    fn with_year(year: u32) -> CslDate {
        CslDate {
            date_parts: vec![vec![year]],
            raw: String::new(),
        }
    }

    #[test]
    fn inline_uses_surname_and_year() {
        let one = CslItem {
            author: vec![name("Smith", "John")],
            issued: with_year(2020),
            ..CslItem::default()
        };
        assert_eq!(inline(&one), "Smith, 2020");

        let two = CslItem {
            author: vec![name("Smith", "John"), name("Doe", "Jane")],
            issued: with_year(2020),
            ..CslItem::default()
        };
        assert_eq!(inline(&two), "Smith & Doe, 2020");

        let three = CslItem {
            author: vec![name("Smith", "J"), name("Doe", "J"), name("Lee", "K")],
            issued: with_year(2020),
            ..CslItem::default()
        };
        assert_eq!(inline(&three), "Smith et al., 2020");

        let org = CslItem {
            author: vec![CslName {
                literal: "世界卫生组织".into(),
                ..CslName::default()
            }],
            issued: with_year(2021),
            ..CslItem::default()
        };
        assert_eq!(inline(&org), "世界卫生组织, 2021");

        assert_eq!(inline(&CslItem::default()), "Unknown, n.d.");
    }

    #[test]
    fn render_article_matches_apa_shape() {
        let item = CslItem {
            kind: "article-journal".into(),
            title: "Graph   Neural Networks".into(),
            author: vec![name("Smith", "John"), name("Doe", "Jane")],
            issued: with_year(2020),
            container_title: "Nature".into(),
            volume: "12".into(),
            issue: "3".into(),
            page: "45-67".into(),
            doi: "10.1/x".into(),
            ..CslItem::default()
        };
        let out = render(&item);
        assert!(
            out.starts_with(
                "Smith, J., & Doe, J. (2020). Graph Neural Networks. *Nature*, **12**(3), 45–67."
            ),
            "{out}"
        );
        assert!(out.ends_with("https://doi.org/10.1/x"), "{out}");
    }

    #[test]
    fn render_handles_chinese_authors_and_missing_year() {
        let item = CslItem {
            kind: "book".into(),
            title: "设计与实现".into(),
            author: vec![name("王", "三")],
            publisher: "机械工业出版社".into(),
            ..CslItem::default()
        };
        let out = render(&item);
        assert_eq!(out, "王三 (n.d.). *设计与实现*. 机械工业出版社.");
    }
}
