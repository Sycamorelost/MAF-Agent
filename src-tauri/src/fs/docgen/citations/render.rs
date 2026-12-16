use super::{
    CitationStyle,
    model::{CslItem, CslName},
};

pub(super) fn render(item: &CslItem, number: usize, style: CitationStyle) -> String {
    // APA：文献表无序号，排序由 citations::transform 负责。
    if style == CitationStyle::Apa {
        return super::apa::render(item);
    }
    let body = match style {
        CitationStyle::Nature => nature(item),
        _ => gb7714(item),
    };
    match style {
        CitationStyle::Nature => format!("{number}. {body}"),
        _ => format!("[{number}] {body}"),
    }
}

fn nature(item: &CslItem) -> String {
    let authors = format_authors(&item.author, 5, "et al.");
    let title = clean(item.title.as_str());
    let year = item
        .year()
        .map(|y| y.to_string())
        .unwrap_or_else(|| "n.d.".into());
    let kind = item.kind.trim().to_ascii_lowercase();
    let tail = match kind.as_str() {
        "article-journal" | "article-magazine" | "article-newspaper" | "article" => {
            let journal = if item.journal().is_empty() {
                String::new()
            } else {
                format!(" *{}*", item.journal())
            };
            let volume = if item.volume.trim().is_empty() {
                String::new()
            } else {
                format!(" **{}**", item.volume.trim())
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
            format!("{journal}{volume}{issue}{pages} ({year}).")
        }
        "book" => {
            let edition = if item.edition.trim().is_empty() {
                String::new()
            } else {
                format!(", {} edn", item.edition.trim())
            };
            format!("{}{} ({year}).", publication(item), edition)
        }
        "chapter" | "paper-conference" => {
            let editors = if item.editor.is_empty() {
                String::new()
            } else {
                format!(" (eds {})", format_authors(&item.editor, 5, "et al."))
            };
            let book = if item.container_title.trim().is_empty() {
                item.event.trim()
            } else {
                item.container_title.trim()
            };
            let pages = if item.page.trim().is_empty() {
                String::new()
            } else {
                format!(", {}", pages(&item.page))
            };
            format!(
                "in *{book}*{editors}{pages} ({}, {year}).",
                publication(item)
            )
        }
        "thesis" => format!(
            "{} thesis, {} ({year}).",
            if item.genre.trim().is_empty() {
                "PhD"
            } else {
                item.genre.trim()
            },
            institution(item)
        ),
        "report" => format!(
            "{} {} ({}, {year}).",
            item.collection_title.trim(),
            item.number.trim(),
            institution(item)
        ),
        "dataset" => format!("{}. {} ({year}).", repository(item), item.doi_or_url()),
        "software" | "computer-program" => {
            format!("{}. {} ({year}).", repository(item), item.doi_or_url())
        }
        "manuscript" | "preprint" | "article-preprint" => {
            let archive = if item.archive.trim().is_empty() {
                "Preprint"
            } else {
                item.archive.trim()
            };
            format!("Preprint at *{archive}* {} ({year}).", item.doi_or_url())
        }
        "webpage" | "post-weblog" => {
            let accessed = item
                .accessed
                .iso()
                .map(|d| format!(" (accessed {d})"))
                .unwrap_or_default();
            format!(
                "*{}*. {}{} ({year}).",
                item.container_title.trim(),
                item.doi_or_url(),
                accessed
            )
        }
        "patent" => format!(
            "Patent {} ({}, {year}).",
            item.number.trim(),
            institution(item)
        ),
        "standard" => format!(
            "Standard {} ({}, {year}).",
            item.number.trim(),
            institution(item)
        ),
        _ => {
            let locator = item.doi_or_url();
            let detail = if locator.is_empty() {
                publication(item)
            } else {
                locator
            };
            format!("{detail} ({year}).")
        }
    };
    join_authors_title(&authors, &title, &tail, ". ")
}

fn gb7714(item: &CslItem) -> String {
    let authors = format_authors(
        &item.author,
        3,
        if has_han_authors(&item.author) {
            "等"
        } else {
            "et al."
        },
    );
    let title = clean(item.title.as_str());
    let year = item
        .year()
        .map(|y| y.to_string())
        .unwrap_or_else(|| "[日期不详]".into());
    let kind = item.kind.trim().to_ascii_lowercase();
    let tail = match kind.as_str() {
        "article-journal" | "article-magazine" | "article-newspaper" | "article" => {
            let issue = if item.issue.trim().is_empty() {
                String::new()
            } else {
                format!("({})", item.issue.trim())
            };
            let volume = if item.volume.trim().is_empty() {
                String::new()
            } else {
                format!(", {}{issue}", item.volume.trim())
            };
            let pages = if item.page.trim().is_empty() {
                String::new()
            } else {
                format!(": {}", pages(&item.page))
            };
            format!("[J]. {}, {year}{volume}{pages}.", item.journal())
        }
        "book" => {
            let edition = if item.edition.trim().is_empty() {
                String::new()
            } else {
                format!(" {}版.", item.edition.trim())
            };
            format!(
                "[M].{edition} {}: {}, {year}{}.",
                place(item),
                publisher(item),
                pages_suffix(&item.page)
            )
        }
        "chapter" | "paper-conference" => {
            let editors = if item.editor.is_empty() {
                String::new()
            } else {
                format!("//{}", format_authors(&item.editor, 3, "et al."))
            };
            format!(
                "[C]{editors} {}. {}: {}, {year}{}.",
                item.container_title.trim(),
                place(item),
                publisher(item),
                pages_suffix(&item.page)
            )
        }
        "thesis" => format!("[D]. {}: {}, {year}.", place(item), institution(item)),
        "report" => format!("[R]. {}: {}, {year}.", place(item), institution(item)),
        "dataset" => online_tail("DS", item, &year),
        "software" | "computer-program" => online_tail("CP", item, &year),
        "manuscript" | "preprint" | "article-preprint" => online_tail("A", item, &year),
        "webpage" | "post-weblog" => online_tail("EB", item, &year),
        "patent" => format!("[P]. {}: {}, {year}.", place(item), item.number.trim()),
        "standard" => format!("[S]. {}: {}, {year}.", place(item), publisher(item)),
        _ => format!("[Z]. {}: {}, {year}.", place(item), publisher(item)),
    };
    join_authors_title(&authors, &title, &tail, "")
}

fn online_tail(code: &str, item: &CslItem, year: &str) -> String {
    let accessed = item.accessed.iso().unwrap_or_else(|| year.to_string());
    let host = if !item.container_title.trim().is_empty() {
        item.container_title.trim()
    } else {
        item.archive.trim()
    };
    let host = if host.is_empty() {
        String::new()
    } else {
        format!(". {host}")
    };
    format!(
        "[{code}/OL]{host}. ({year})[{accessed}]. {}.",
        item.doi_or_url()
    )
}

fn format_authors(names: &[CslName], limit: usize, more: &str) -> String {
    if names.is_empty() {
        return String::new();
    }
    // Nature:超过 5 位只列第一作者;GB/T 7714:超过 3 位列前三位。
    let take = if limit == 5 && names.len() > 5 {
        1
    } else {
        limit
    };
    let mut values: Vec<String> = names.iter().take(take).map(name).collect();
    if names.len() > limit {
        values.push(more.to_string());
    }
    values.join(", ")
}

fn name(name: &CslName) -> String {
    if !name.literal.trim().is_empty() {
        return clean(&name.literal);
    }
    let family = clean(&name.family);
    let given = clean(&name.given);
    if has_han(&family) || has_han(&given) {
        return format!("{family}{given}");
    }
    let initials: String = given
        .split(|c: char| c.is_whitespace() || c == '-' || c == '.')
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.chars().next())
        .map(|c| format!("{}.", c.to_ascii_uppercase()))
        .collect::<Vec<_>>()
        .join(" ");
    if initials.is_empty() {
        family
    } else if family.is_empty() {
        initials
    } else {
        format!("{family} {initials}")
    }
}

fn join_authors_title(authors: &str, title: &str, tail: &str, separator: &str) -> String {
    let prefix = if authors.is_empty() {
        title.to_string()
    } else {
        format!("{}. {title}", authors.trim_end_matches('.'))
    };
    format!(
        "{}{}{}",
        prefix.trim_end_matches('.'),
        separator,
        tail.trim()
    )
}

fn publication(item: &CslItem) -> String {
    match (place(item), publisher(item)) {
        ("", "") => "出版信息不详".into(),
        ("", publisher) => publisher.into(),
        (place, "") => place.into(),
        (place, publisher) => format!("{place}: {publisher}"),
    }
}

fn place(item: &CslItem) -> &str {
    let value = item.publisher_place.trim();
    if value.is_empty() {
        "[出版地不详]"
    } else {
        value
    }
}
fn publisher(item: &CslItem) -> &str {
    let value = item.publisher.trim();
    if value.is_empty() {
        "[出版者不详]"
    } else {
        value
    }
}
fn institution(item: &CslItem) -> &str {
    let value = if item.institution.trim().is_empty() {
        item.publisher.trim()
    } else {
        item.institution.trim()
    };
    if value.is_empty() {
        "机构不详"
    } else {
        value
    }
}
fn repository(item: &CslItem) -> &str {
    let value = if item.archive.trim().is_empty() {
        item.publisher.trim()
    } else {
        item.archive.trim()
    };
    if value.is_empty() {
        "Repository"
    } else {
        value
    }
}
fn pages(value: &str) -> String {
    value.trim().replace('-', "–")
}
fn pages_suffix(value: &str) -> String {
    if value.trim().is_empty() {
        String::new()
    } else {
        format!(": {}", pages(value))
    }
}
fn clean(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn has_han(value: &str) -> bool {
    value
        .chars()
        .any(|c| matches!(c as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF))
}
fn has_han_authors(names: &[CslName]) -> bool {
    names
        .iter()
        .any(|n| has_han(&n.family) || has_han(&n.given) || has_han(&n.literal))
}
