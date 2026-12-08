//! 单位表：SI 基本量、常用导出单位与中文别名 → 量纲向量。
//!
//! 认不出返回 `None`，调用方据此把该符号/等式计入「无法判定」，不假装通过。

use super::dimension::{Dim, Parser, ZERO, tokenize};

/// 常见单位的量纲表（SI 基本 + 常用导出单位）。
fn named_unit(name: &str) -> Option<Dim> {
    let d = |m, l, t, i, th, n, j| [m, l, t, i, th, n, j];
    Some(match name {
        "kg" | "g" => d(1, 0, 0, 0, 0, 0, 0),
        "m" => d(0, 1, 0, 0, 0, 0, 0),
        "s" => d(0, 0, 1, 0, 0, 0, 0),
        "a" => d(0, 0, 0, 1, 0, 0, 0),
        "k" => d(0, 0, 0, 0, 1, 0, 0),
        "mol" => d(0, 0, 0, 0, 0, 1, 0),
        "cd" => d(0, 0, 0, 0, 0, 0, 1),
        "n" => d(1, 1, -2, 0, 0, 0, 0),
        "j" => d(1, 2, -2, 0, 0, 0, 0),
        "w" => d(1, 2, -3, 0, 0, 0, 0),
        "pa" => d(1, -1, -2, 0, 0, 0, 0),
        "hz" => d(0, 0, -1, 0, 0, 0, 0),
        "c" => d(0, 0, 1, 1, 0, 0, 0),
        "v" => d(1, 2, -3, -1, 0, 0, 0),
        "f" => d(-1, -2, 4, 2, 0, 0, 0),
        "t" => d(1, 0, -2, -1, 0, 0, 0),
        "h" => d(1, 2, -2, -2, 0, 0, 0),
        "gy" | "sv" => d(0, 2, -2, 0, 0, 0, 0),
        "l" => d(0, 3, 0, 0, 0, 0, 0),
        _ => return None,
    })
}

/// 中文单位别名。
fn chinese_unit(name: &str) -> Option<Dim> {
    let d = |m, l, t| [m, l, t, 0, 0, 0, 0];
    Some(match name {
        "米" => d(0, 1, 0),
        "千米" | "公里" => d(0, 1, 0),
        "秒" => d(0, 0, 1),
        "分钟" | "小时" | "天" => d(0, 0, 1),
        "千克" | "公斤" | "吨" | "克" => d(1, 0, 0),
        "平方米" => d(0, 2, 0),
        "立方米" => d(0, 3, 0),
        "米每秒" => d(0, 1, -1),
        _ => return None,
    })
}

/// 先查 SI/导出单位，再查中文别名；都认不出返回 `None`。
pub(crate) fn unit_name(name: &str) -> Option<Dim> {
    named_unit(name).or_else(|| chinese_unit(name))
}

const DIMENSIONLESS: [&str; 8] = ["无量纲", "无单位", "1", "-", "—", "%", "％", "倍"];

/// 把单位字符串解析成量纲向量；认不出返回 `None`。
pub(crate) fn unit_dim(raw: &str) -> Option<Dim> {
    let text = raw.trim();
    if text.is_empty() {
        return None;
    }
    if DIMENSIONLESS.contains(&text.to_ascii_lowercase().as_str()) || DIMENSIONLESS.contains(&text)
    {
        return Some(ZERO);
    }
    let tokens = tokenize(text)?;
    let mut parser = Parser {
        tokens,
        pos: 0,
        lookup: None,
    };
    let dim = parser.parse_expr().ok()?;
    if parser.pos == parser.tokens.len() {
        Some(dim)
    } else {
        None
    }
}
