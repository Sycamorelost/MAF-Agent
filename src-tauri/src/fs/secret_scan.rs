//! N6:敏感信息落盘扫描。
//!
//! 写类工具在落盘前扫描待写文本,命中 6 类密钥形态时按策略处理:
//! - `off`   不扫描
//! - `warn`  仅告警(写审计 + 日志,默认)
//! - `block` 拒绝写入(返回 `secret_blocked`)
//!
//! 只在 Task 模式生效(Chat 模式本就无法调用写类工具)。

use std::sync::OnceLock;

use regex::Regex;

/// 单次扫描的文本上限:超过部分不再扫描(避免超大文档拖慢工具调用)。
pub const MAX_SCAN_CHARS: usize = 200_000;

/// 密钥类别(用于审计与错误文案)。
pub const CLASSES: [&str; 6] = [
    "openai_key",
    "github_token",
    "private_key",
    "conn_string",
    "bearer_token",
    "jwt",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    Off,
    Warn,
    Block,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// CLASSES 中的类别名
    pub class: &'static str,
    /// 所在行号(从 1 开始)
    pub line: usize,
    /// 脱敏预览(保留前 4 个字符,其余打码)
    pub preview: String,
}

fn patterns() -> &'static [(usize, Regex)] {
    static PATTERNS: OnceLock<Vec<(usize, Regex)>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        vec![
            (
                0,
                Regex::new(r"sk-[A-Za-z0-9_-]{20,}").expect("openai key pattern"),
            ),
            (
                1,
                Regex::new(r"(gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,})")
                    .expect("github token pattern"),
            ),
            (
                2,
                Regex::new(r"-----BEGIN [A-Z ]*PRIVATE KEY-----").expect("pem pattern"),
            ),
            (
                3,
                Regex::new(
                    r"(?i)(postgres|postgresql|mysql|mongodb(\+srv)?|redis|amqp|mssql)://[^\s:/@]+:[^\s@]+@",
                )
                .expect("conn string pattern"),
            ),
            (
                4,
                Regex::new(r"Bearer\s+[A-Za-z0-9._\-]{20,}").expect("bearer pattern"),
            ),
            (
                5,
                Regex::new(r"eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}")
                    .expect("jwt pattern"),
            ),
        ]
    })
}

/// 赋值式密钥(`api_key=xxx` / `token: xxx` 等),用于日志脱敏。
fn assignment_pattern() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        Regex::new(
            r#"(?i)\b(api[_-]?key|token|password|passwd|secret)\b(\s*[:=]\s*)([^\s,;"']{6,})"#,
        )
        .expect("assignment pattern")
    })
}

/// 读取设置里的策略(缺省 / 未知值一律按 warn)。
pub fn policy() -> Policy {
    match crate::settings::load().secret_scan.as_str() {
        "off" => Policy::Off,
        "block" => Policy::Block,
        _ => Policy::Warn,
    }
}

fn mask(hit: &str) -> String {
    let head: String = hit.chars().take(4).collect();
    format!("{head}***")
}

/// 扫描文本,返回命中项(同类多行会各报一条,最多 20 条)。
pub fn scan(text: &str) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    let limited: String = text.chars().take(MAX_SCAN_CHARS).collect();
    for (index, line) in limited.lines().enumerate() {
        for (class_index, regex) in patterns() {
            if let Some(m) = regex.find(line) {
                out.push(Finding {
                    class: CLASSES[*class_index],
                    line: index + 1,
                    preview: mask(m.as_str()),
                });
                if out.len() >= 20 {
                    return out;
                }
            }
        }
    }
    out
}

/// 把文本中的密钥形态替换为「前 4 位 + ***」,返回替换次数。
///
/// 用于崩溃日志与诊断包落盘前脱敏:普通文本原样返回;命中 6 类密钥形态
/// 与赋值式写法(`api_key=xxx` / `token: xxx`)都会被替换。
pub fn redact(text: &str) -> (String, usize) {
    let mut out = text.to_string();
    let mut count = 0usize;
    for (_, regex) in patterns() {
        out = regex
            .replace_all(&out, |caps: &regex::Captures<'_>| {
                count += 1;
                mask(&caps[0])
            })
            .into_owned();
    }
    out = assignment_pattern()
        .replace_all(&out, |caps: &regex::Captures<'_>| {
            count += 1;
            format!("{}{}***", &caps[1], &caps[2])
        })
        .into_owned();
    (out, count)
}

/// 是否 Task 模式(只有 Task 才做落盘扫描)。
pub fn applies_to(session_id: Option<&str>) -> bool {
    crate::db::sessions::resolve_mode(session_id) == "task"
}

/// 命中摘要(写日志与审计用):`class@line` 去重后按类别归并。
pub fn summarize(findings: &[Finding]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for finding in findings {
        let item = format!("{}@{}", finding.class, finding.line);
        if !parts.contains(&item) {
            parts.push(item);
        }
    }
    parts.join(",")
}

/// 把命中写入审计目录(与 fs 写操作同一条审计流)。
pub fn audit_findings(tool_name: &str, findings: &[Finding], blocked: bool) {
    if findings.is_empty() {
        return;
    }
    crate::mcp::audit(
        &crate::paths::data_dir(),
        "secret_scan",
        "fs",
        tool_name,
        &format!(
            "{};blocked={blocked};preview={}",
            summarize(findings),
            findings
                .iter()
                .map(|f| f.preview.clone())
                .collect::<Vec<_>>()
                .join("|")
        ),
    );
}

#[cfg(test)]
#[path = "secret_scan_tests.rs"]
mod tests;
