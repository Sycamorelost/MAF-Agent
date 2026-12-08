//! 量纲代数：7 个 SI 基本量的整数指数向量 + 纯文本算式解析器。
//!
//! 这里只负责把 token 序列算成量纲向量；单位表在 `units`，符号表审计在 `symbols`。
//! 加减法两侧量纲不一致直接判错，认不出的符号返回 `Unknown` 而不是假定通过。

use std::collections::HashMap;

use super::units::unit_name;

/// 7 个 SI 基本量的指数向量（质量/长度/时间/电流/温度/物质量/光强）。
pub(crate) type Dim = [i8; 7];

const AXES: [&str; 7] = ["M", "L", "T", "I", "Θ", "N", "J"];
/// 全零向量 = 无量纲。
pub(crate) const ZERO: Dim = [0; 7];

fn mul(a: Dim, b: Dim) -> Dim {
    let mut out = ZERO;
    for i in 0..7 {
        out[i] = a[i] + b[i];
    }
    out
}

fn div(a: Dim, b: Dim) -> Dim {
    let mut out = ZERO;
    for i in 0..7 {
        out[i] = a[i] - b[i];
    }
    out
}

fn pow(a: Dim, n: i32) -> Option<Dim> {
    let mut out = ZERO;
    for i in 0..7 {
        out[i] = a[i].checked_mul(n as i8)?;
    }
    Some(out)
}

pub(crate) fn render_dim(d: Dim) -> String {
    let parts: Vec<String> = (0..7)
        .filter(|&i| d[i] != 0)
        .map(|i| {
            if d[i] == 1 {
                AXES[i].to_string()
            } else {
                format!("{}^{}", AXES[i], d[i])
            }
        })
        .collect();
    if parts.is_empty() {
        "无量纲".into()
    } else {
        parts.join("·")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Token {
    Name(String),
    Num,
    Add,
    Sub,
    Mul,
    Div,
    Sup(i32),
    LParen,
    RParen,
}

const SUPERSCRIPTS: [(char, i32); 10] = [
    ('⁰', 0),
    ('¹', 1),
    ('²', 2),
    ('³', 3),
    ('⁴', 4),
    ('⁵', 5),
    ('⁶', 6),
    ('⁷', 7),
    ('⁸', 8),
    ('⁹', 9),
];

pub(crate) fn tokenize(text: &str) -> Option<Vec<Token>> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        match c {
            ' ' | '\t' | '\u{00a0}' => i += 1,
            '·' | '*' | '×' | '⋅' => {
                out.push(Token::Mul);
                i += 1;
            }
            '/' | '÷' => {
                out.push(Token::Div);
                i += 1;
            }
            '^' => {
                i += 1;
                let mut sign = 1;
                while i < chars.len() && chars[i] == ' ' {
                    i += 1;
                }
                if i < chars.len() && (chars[i] == '-' || chars[i] == '−') {
                    sign = -1;
                    i += 1;
                } else if i < chars.len() && chars[i] == '+' {
                    i += 1;
                }
                while i < chars.len() && chars[i] == ' ' {
                    i += 1;
                }
                let start = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                if start == i {
                    return None;
                }
                let digits: String = chars[start..i].iter().collect();
                out.push(Token::Sup(sign * digits.parse::<i32>().ok()?));
            }
            '+' => {
                out.push(Token::Add);
                i += 1;
            }
            '-' | '−' => {
                out.push(Token::Sub);
                i += 1;
            }
            '(' | '（' | '[' => {
                out.push(Token::LParen);
                i += 1;
            }
            ')' | '）' | ']' => {
                out.push(Token::RParen);
                i += 1;
            }
            _ if c.is_ascii_digit() || c == '.' => {
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                out.push(Token::Num);
            }
            _ if c.is_alphanumeric() || c == 'µ' || c == 'Ω' || c == '°' => {
                let start = i;
                while i < chars.len()
                    && (chars[i].is_alphanumeric()
                        || chars[i] == 'µ'
                        || chars[i] == 'Ω'
                        || chars[i] == '°'
                        || chars[i] == '_')
                {
                    i += 1;
                }
                let mut name: String = chars[start..i].iter().collect();
                // 上标指数：m² / s⁻¹
                let mut exp: Option<i32> = None;
                while i < chars.len() {
                    if let Some((_, digit)) = SUPERSCRIPTS.iter().find(|(s, _)| *s == chars[i]) {
                        let mut value = *digit;
                        // 连续上标按十进制拼接
                        if let Some(prev) = exp {
                            value = prev.saturating_mul(10).saturating_add(*digit);
                        }
                        exp = Some(value);
                        i += 1;
                    } else {
                        break;
                    }
                }
                if let Some(exp) = exp {
                    out.push(Token::Name(name.to_ascii_lowercase()));
                    out.push(Token::Sup(exp));
                } else {
                    // m2 / m3 这类尾随数字写法：整体不是已知单位时拆成 名字 + 指数
                    let lower = name.to_ascii_lowercase();
                    let stripped = lower.trim_end_matches(|c: char| c.is_ascii_digit());
                    if stripped != lower && !stripped.is_empty() && unit_name(&lower).is_none() {
                        let tail = &lower[stripped.len()..];
                        if let Ok(exp) = tail.parse::<i32>() {
                            name.truncate(stripped.len());
                            out.push(Token::Name(name.to_ascii_lowercase()));
                            out.push(Token::Sup(exp));
                            continue;
                        }
                    }
                    out.push(Token::Name(lower));
                }
            }
            _ => return None,
        }
    }
    if out.is_empty() { None } else { Some(out) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EvalError {
    Unknown,
    Mismatch,
}

pub(crate) struct Parser<'a> {
    pub(crate) tokens: Vec<Token>,
    pub(crate) pos: usize,
    /// 等式解析时用符号表查量纲；单位解析时为 `None`（只用 named_unit）。
    pub(crate) lookup: Option<&'a HashMap<String, Dim>>,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    pub(crate) fn parse_expr(&mut self) -> Result<Dim, EvalError> {
        let acc = self.parse_term()?;
        loop {
            match self.peek() {
                Some(Token::Add) => {
                    self.pos += 1;
                    let rhs = self.parse_term()?;
                    if rhs != acc {
                        return Err(EvalError::Mismatch);
                    }
                }
                Some(Token::Sub) => {
                    self.pos += 1;
                    let rhs = self.parse_term()?;
                    if rhs != acc {
                        return Err(EvalError::Mismatch);
                    }
                }
                _ => return Ok(acc),
            }
        }
    }

    fn parse_term(&mut self) -> Result<Dim, EvalError> {
        let mut acc = self.parse_factor()?;
        loop {
            match self.peek() {
                Some(Token::Mul) => {
                    self.pos += 1;
                    acc = mul(acc, self.parse_factor()?);
                }
                Some(Token::Div) => {
                    self.pos += 1;
                    acc = div(acc, self.parse_factor()?);
                }
                // 隐式乘法：kg m s^-2
                Some(Token::Name(_)) | Some(Token::LParen) => {
                    acc = mul(acc, self.parse_factor()?);
                }
                _ => return Ok(acc),
            }
        }
    }

    fn parse_factor(&mut self) -> Result<Dim, EvalError> {
        let mut dim = match self.peek().cloned() {
            Some(Token::Num) => {
                self.pos += 1;
                ZERO
            }
            Some(Token::Name(name)) => {
                self.pos += 1;
                // 等式里符号表优先：`t` 在表里是时间，不应被当成特斯拉(T)。
                let resolved = match self.lookup {
                    Some(map) => map.get(&name).copied().or_else(|| unit_name(&name)),
                    None => unit_name(&name),
                };
                match resolved {
                    Some(d) => d,
                    None => return Err(EvalError::Unknown),
                }
            }
            Some(Token::LParen) => {
                self.pos += 1;
                let inner = self.parse_expr()?;
                match self.peek() {
                    Some(Token::RParen) => {
                        self.pos += 1;
                    }
                    _ => return Err(EvalError::Unknown),
                }
                inner
            }
            _ => return Err(EvalError::Unknown),
        };
        if let Some(Token::Sup(exp)) = self.peek().cloned() {
            self.pos += 1;
            dim = match pow(dim, exp) {
                Some(d) => d,
                None => return Err(EvalError::Unknown),
            };
        }
        Ok(dim)
    }
}
