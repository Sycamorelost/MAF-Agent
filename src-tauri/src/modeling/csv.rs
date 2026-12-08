//! 极简 CSV/TSV 解析与单元格类型猜测（数据契约的底层工具）。
//!
//! 只支持双引号包裹与 `""` 转义，逗号/制表符按首行自动识别；
//! 行数有上限，避免把巨型文件整块读进内存。

const MAX_ROWS: usize = 200_000;

pub(crate) fn is_missing(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "" | "na" | "n/a" | "null" | "none" | "nan" | "-" | "—"
    )
}

pub(crate) fn looks_like_date(raw: &str) -> bool {
    let text = raw.trim();
    let bytes = text.as_bytes();
    if bytes.len() < 8 {
        return false;
    }
    let digits = bytes.iter().filter(|b| b.is_ascii_digit()).count();
    digits >= 6
        && (text.contains('-') || text.contains('/'))
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '-' | '/' | ':' | ' ' | 'T' | '.' | 'Z'))
}

pub(crate) fn looks_like_bool(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "true" | "false" | "yes" | "no" | "0" | "1" | "是" | "否"
    )
}

/// 极简 CSV 解析：支持双引号包裹与 `""` 转义，逗号/制表符自动识别。
pub(crate) fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let delimiter = if text.lines().next().unwrap_or("").contains('\t') {
        '\t'
    } else {
        ','
    };
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            c if c == delimiter => row.push(std::mem::take(&mut field)),
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
                if rows.len() > MAX_ROWS {
                    break;
                }
            }
            _ => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}
