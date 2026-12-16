//! BibTeX 本地解析与 DOI → CSL-JSON 元数据导入。

use std::collections::HashMap;

use serde_json::Value;

use super::model::{CslDate, CslItem, CslName};

const MAX_BIBTEX_BYTES: usize = 1024 * 1024;
const MAX_CROSSREF_BYTES: usize = 2 * 1024 * 1024;

/// 解析常用 BibTeX 条目;不支持宏展开,遇到结构错误会指出条目位置。
pub fn parse_bibtex(source: &str) -> Result<Vec<CslItem>, String> {
    if source.len() > MAX_BIBTEX_BYTES {
        return Err("BibTeX 超过 1 MiB 上限".into());
    }
    let mut out = Vec::new();
    let mut cursor = 0usize;
    while let Some(relative) = source[cursor..].find('@') {
        let at = cursor + relative;
        let rest = &source[at + 1..];
        let open = rest
            .find('{')
            .ok_or_else(|| format!("BibTeX @ 后缺少条目左花括号(偏移 {at})"))?;
        let kind = rest[..open].trim().to_ascii_lowercase();
        let open = at + 1 + open;
        let close = matching_brace(source, open)?;
        let body = &source[open + 1..close];
        cursor = close + 1;
        if matches!(kind.as_str(), "comment" | "preamble" | "string") {
            continue;
        }
        let Some(split) = split_top_level(body, ',').into_iter().next() else {
            return Err(format!("BibTeX {kind} 条目缺少 citation key"));
        };
        let id = body[..split].trim();
        if id.is_empty() {
            return Err(format!("BibTeX {kind} 条目 citation key 为空"));
        }
        let fields = parse_fields(&body[split + 1..])?;
        out.push(item_from_fields(id, &kind, fields)?);
    }
    if out.is_empty() && source.trim().is_empty() {
        return Ok(out);
    }
    if out.is_empty() {
        return Err("BibTeX 未找到可导入的文献条目".into());
    }
    Ok(out)
}

/// 匹配条目左花括号对应的右花括号（拆块与解析共用同一实现）。
pub(super) fn matching_brace(source: &str, open: usize) -> Result<usize, String> {
    let mut depth = 0usize;
    let mut escaped = false;
    for (offset, c) in source[open..].char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
        } else if c == '{' {
            depth += 1;
        } else if c == '}' {
            depth = depth
                .checked_sub(1)
                .ok_or_else(|| format!("BibTeX 花括号不匹配(偏移 {})", open + offset))?;
            if depth == 0 {
                return Ok(open + offset);
            }
        }
    }
    Err(format!("BibTeX 条目缺少右花括号(偏移 {open})"))
}

/// 返回所有顶层分隔符位置,字段值中的逗号不会误拆。
fn split_top_level(text: &str, delimiter: char) -> Vec<usize> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut quoted = false;
    let mut escaped = false;
    for (idx, c) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            '"' if depth == 0 => quoted = !quoted,
            _ => {}
        }
        if c == delimiter && depth == 0 && !quoted {
            out.push(idx);
        }
    }
    out
}

fn parse_fields(body: &str) -> Result<HashMap<String, String>, String> {
    let mut out = HashMap::new();
    let mut start = 0usize;
    for end in split_top_level(body, ',')
        .into_iter()
        .chain(std::iter::once(body.len()))
    {
        let field = body[start..end].trim();
        start = end + 1;
        if field.is_empty() {
            continue;
        }
        let (key, value) = field
            .split_once('=')
            .ok_or_else(|| format!("BibTeX 字段缺少 `=`:{field}"))?;
        out.insert(key.trim().to_ascii_lowercase(), value.trim().to_string());
    }
    Ok(out)
}

fn item_from_fields(
    id: &str,
    entry_kind: &str,
    fields: HashMap<String, String>,
) -> Result<CslItem, String> {
    let get = |keys: &[&str]| -> String {
        keys.iter()
            .find_map(|key| fields.get(*key))
            .map(|value| clean_value(value))
            .unwrap_or_default()
    };
    let get_raw = |keys: &[&str]| -> String {
        keys.iter()
            .find_map(|key| fields.get(*key))
            .cloned()
            .unwrap_or_default()
    };
    let title = get(&["title"]);
    if title.is_empty() {
        return Err(format!("BibTeX 条目 `{id}` 缺少 title"));
    }
    let kind = match entry_kind {
        "article" => "article-journal",
        "book" => "book",
        "incollection" | "inbook" => "chapter",
        "inproceedings" | "conference" => "paper-conference",
        "phdthesis" | "mastersthesis" | "thesis" => "thesis",
        "techreport" | "report" => "report",
        "dataset" => "dataset",
        "unpublished" | "preprint" => "preprint",
        "online" | "webpage" => "webpage",
        _ => "document",
    };
    let authors = get_raw(&["author"]);
    let editors = get_raw(&["editor"]);
    let year = get(&["year"]).parse::<u32>().ok();
    let container = if matches!(kind, "chapter" | "paper-conference") {
        get(&["booktitle"])
    } else {
        get(&["journal", "journaltitle"])
    };
    let number = get(&["number"]);
    let issue = if kind == "article-journal" {
        number.clone()
    } else {
        String::new()
    };
    Ok(CslItem {
        id: id.to_string(),
        kind: kind.into(),
        title,
        author: parse_names(&authors),
        editor: parse_names(&editors),
        container_title: container,
        volume: get(&["volume"]),
        issue,
        page: get(&["pages"]).replace("--", "–"),
        publisher: get(&["publisher"]),
        publisher_place: get(&["address", "location"]),
        edition: get(&["edition"]),
        institution: get(&["institution", "school"]),
        archive: get(&["archive", "eprinttype"]),
        archive_location: get(&["eprint"]),
        genre: get(&["type"]),
        number,
        issued: CslDate {
            date_parts: year.map(|y| vec![vec![y]]).unwrap_or_default(),
            raw: String::new(),
        },
        accessed: CslDate {
            raw: get(&["urldate"]),
            ..CslDate::default()
        },
        doi: get(&["doi"]),
        url: get(&["url"]),
        ..CslItem::default()
    })
}

fn clean_value(raw: &str) -> String {
    unwrap_outer(raw)
        .replace(['{', '}'], "")
        .replace(['~', '\n', '\r', '\t'], " ")
        .replace("\\&", "&")
        .replace("\\%", "%")
        .replace("\\_", "_")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn unwrap_outer(raw: &str) -> &str {
    let value = raw.trim();
    if (value.starts_with('{') && value.ends_with('}'))
        || (value.starts_with('"') && value.ends_with('"'))
    {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

fn parse_names(raw: &str) -> Vec<CslName> {
    split_authors(unwrap_outer(raw))
        .into_iter()
        .filter(|name| !name.trim().is_empty())
        .map(|raw_name| {
            let trimmed = raw_name.trim();
            if trimmed.starts_with('{') && trimmed.ends_with('}') {
                return CslName {
                    literal: clean_value(trimmed),
                    ..CslName::default()
                };
            }
            let name = clean_value(trimmed);
            if let Some((family, given)) = name.split_once(',') {
                CslName {
                    family: family.trim().into(),
                    given: given.trim().into(),
                    literal: String::new(),
                }
            } else {
                let mut parts = name.rsplitn(2, ' ');
                let family = parts.next().unwrap_or("").to_string();
                let given = parts.next().unwrap_or("").to_string();
                CslName {
                    family,
                    given,
                    literal: String::new(),
                }
            }
        })
        .collect()
}

fn split_authors(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    let bytes = raw.as_bytes();
    let mut idx = 0usize;
    while idx < bytes.len() {
        match bytes[idx] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        if depth == 0 && raw[idx..].starts_with(" and ") {
            out.push(&raw[start..idx]);
            idx += 5;
            start = idx;
        } else {
            idx += raw[idx..].chars().next().map(char::len_utf8).unwrap_or(1);
        }
    }
    out.push(&raw[start..]);
    out
}

/// 从 Crossref 获取 DOI 元数据;最多 20 条,避免一次导出产生无界网络请求。
pub async fn fetch_dois(raw: &[String]) -> Result<Vec<CslItem>, String> {
    if raw.len() > 20 {
        return Err("dois 一次最多导入 20 条".into());
    }
    let client = crate::websearch::fetch::http_client();
    let mut out = Vec::with_capacity(raw.len());
    for raw in raw {
        let doi = normalize_doi(raw)?;
        let mut url = reqwest::Url::parse("https://api.crossref.org/works/")
            .map_err(|e| format!("Crossref URL 初始化失败:{e}"))?;
        url.path_segments_mut()
            .map_err(|_| "Crossref URL 不支持路径段".to_string())?
            .push(&doi);
        let response = client
            .get(url)
            .header(reqwest::header::ACCEPT, "application/json")
            .send()
            .await
            .map_err(|e| format!("DOI `{doi}` 元数据请求失败:{e}"))?;
        if !response.status().is_success() {
            return Err(format!("DOI `{doi}` 元数据请求返回 {}", response.status()));
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|e| format!("DOI `{doi}` 响应读取失败:{e}"))?;
        if bytes.len() > MAX_CROSSREF_BYTES {
            return Err(format!("DOI `{doi}` 元数据超过 2 MiB 上限"));
        }
        let value: Value =
            serde_json::from_slice(&bytes).map_err(|e| format!("DOI `{doi}` 返回非法 JSON:{e}"))?;
        out.push(csl_from_crossref(value, &doi)?);
    }
    Ok(out)
}

pub(super) fn normalize_doi(raw: &str) -> Result<String, String> {
    let mut doi = raw.trim();
    for prefix in ["https://doi.org/", "http://doi.org/", "doi:"] {
        if let Some(rest) = doi.strip_prefix(prefix) {
            doi = rest;
            break;
        }
    }
    let doi = doi.trim();
    if doi.len() > 200
        || !doi.starts_with("10.")
        || !doi.contains('/')
        || doi.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(format!("非法 DOI `{raw}`"));
    }
    Ok(doi.to_string())
}

pub(super) fn csl_from_crossref(value: Value, doi: &str) -> Result<CslItem, String> {
    let mut message = value
        .get("message")
        .cloned()
        .ok_or_else(|| format!("DOI `{doi}` 的 Crossref 响应缺少 message"))?;
    for key in ["title", "container-title", "short-container-title"] {
        if let Some(first) = message
            .get(key)
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .and_then(Value::as_str)
            .map(str::to_string)
        {
            message[key] = Value::String(first);
        }
    }
    if let Some(short) = message.get("short-container-title").cloned() {
        message["container-title-short"] = short;
    }
    message["id"] = Value::String(doi.into());
    message["DOI"] = Value::String(doi.into());
    let kind = message
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("document");
    message["type"] = Value::String(
        match kind {
            "journal-article" => "article-journal",
            "book-chapter" => "chapter",
            "proceedings-article" => "paper-conference",
            "posted-content" => "preprint",
            other => other,
        }
        .into(),
    );
    let item: CslItem =
        serde_json::from_value(message).map_err(|e| format!("DOI `{doi}` 元数据字段不兼容:{e}"))?;
    if item.title.trim().is_empty() {
        return Err(format!("DOI `{doi}` 元数据缺少标题"));
    }
    Ok(item)
}
