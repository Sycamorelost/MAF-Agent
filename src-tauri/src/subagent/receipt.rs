//! 子代理最终回执的宽松解析与严格限额。

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::worktree::WorktreeReceipt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReceiptStatus {
    Completed,
    Partial,
    Failed,
}

impl ReceiptStatus {
    fn parse(value: Option<&str>, fallback: Self) -> Self {
        match value {
            Some("completed") => Self::Completed,
            Some("partial") => Self::Partial,
            Some("failed") => Self::Failed,
            _ => fallback,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiptRisk {
    /// high / medium / low
    pub level: String,
    pub file: String,
    #[serde(default)]
    pub line: Option<u32>,
    pub reason: String,
    #[serde(default)]
    pub suggestion: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiptEvidence {
    pub command: String,
    #[serde(default)]
    pub exit_code: Option<i32>,
    #[serde(default)]
    pub excerpt: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    pub status: ReceiptStatus,
    pub summary: String,
    pub files: Vec<String>,
    pub artifacts: Vec<String>,
    pub issues: Vec<String>,
    pub tests: Option<String>,
    /// N4:子代理自报风险(不超过 20 条)
    #[serde(default)]
    pub risks: Vec<ReceiptRisk>,
    /// N4:子代理给出的命令证据(不超过 10 条)
    #[serde(default)]
    pub evidence: Vec<ReceiptEvidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<WorktreeReceipt>,
}

impl Receipt {
    pub fn failure(reason: &str, files: Vec<String>) -> Self {
        parse(reason, ReceiptStatus::Failed, files, Some(reason))
    }

    pub fn partial(reason: &str, files: Vec<String>) -> Self {
        parse(reason, ReceiptStatus::Partial, files, Some(reason))
    }
}

/// 解析最终正文；接受纯 JSON、json 围栏或正文中嵌入的一个 JSON 对象。
/// 无论模型是否遵循协议，都保留正文摘要、实际改动文件与执行错误。
pub fn parse(
    text: &str,
    fallback: ReceiptStatus,
    changed_files: Vec<String>,
    execution_error: Option<&str>,
) -> Receipt {
    let value = extract_json(text);
    let object = value.as_ref().and_then(Value::as_object);
    let parsed = object.is_some();
    let status = object
        .map(|o| ReceiptStatus::parse(o.get("status").and_then(Value::as_str), fallback))
        .unwrap_or(fallback);
    let mut summary = object
        .and_then(|o| o.get("summary"))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| clip(text.trim(), 4000));
    if summary.trim().is_empty() {
        summary = if parsed {
            "子代理未提供摘要。".into()
        } else {
            "子代理未返回内容。".into()
        };
    }

    // 实际改动优先，避免模型给满 30 项后把真实文件挤掉。
    let mut files = changed_files
        .into_iter()
        .filter(|file| !file.trim().is_empty())
        .collect::<Vec<_>>();
    for file in object
        .map(|o| string_list(o.get("files")))
        .unwrap_or_default()
    {
        if !files.contains(&file) {
            files.push(file);
        }
    }
    let artifacts = object
        .map(|o| string_list(o.get("artifacts")))
        .unwrap_or_default();
    // 执行原因同样优先保留，它是 Worker 失败回执的必需信息。
    let mut issues = Vec::new();
    if let Some(error) = execution_error.filter(|e| !e.trim().is_empty()) {
        issues.push(error.to_owned());
    }
    if !parsed {
        issues.push("最终正文不是可解析的回执 JSON，已保留原始摘要。".into());
    }
    issues.extend(
        object
            .map(|o| string_list(o.get("issues")))
            .unwrap_or_default(),
    );
    if status == ReceiptStatus::Failed && issues.is_empty() {
        issues.push("子代理执行失败。".into());
    }
    let tests = object
        .and_then(|o| o.get("tests"))
        .and_then(Value::as_str)
        .map(|s| clip(s, 4000));

    // N4:子代理自报风险与证据;字段缺失时留空,不阻断回执主流程。
    let risks = object
        .map(|o| object_list(o.get("risks")))
        .unwrap_or_default()
        .into_iter()
        .filter(|r| {
            !r.get("reason")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .is_empty()
        })
        .take(20)
        .map(|r| ReceiptRisk {
            level: r
                .get("level")
                .and_then(Value::as_str)
                .unwrap_or("medium")
                .to_lowercase(),
            file: r
                .get("file")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            line: r.get("line").and_then(Value::as_u64).map(|n| n as u32),
            reason: clip(r.get("reason").and_then(Value::as_str).unwrap_or(""), 500),
            suggestion: clip(
                r.get("suggestion").and_then(Value::as_str).unwrap_or(""),
                500,
            ),
        })
        .collect();
    let evidence = object
        .map(|o| object_list(o.get("evidence")))
        .unwrap_or_default()
        .into_iter()
        .filter(|e| {
            !e.get("command")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .is_empty()
        })
        .take(10)
        .map(|e| ReceiptEvidence {
            command: clip(e.get("command").and_then(Value::as_str).unwrap_or(""), 500),
            exit_code: e.get("exit_code").and_then(Value::as_i64).map(|n| n as i32),
            excerpt: clip(e.get("excerpt").and_then(Value::as_str).unwrap_or(""), 1000),
        })
        .collect();

    Receipt {
        status,
        summary: clip(&summary, 4000),
        files: limit_list(files),
        artifacts: limit_list(artifacts),
        issues: limit_list(issues),
        tests,
        risks,
        evidence,
        worktree: None,
    }
}

fn extract_json(text: &str) -> Option<Value> {
    let trimmed = text.trim();
    if let Ok(value @ Value::Object(_)) = serde_json::from_str(trimmed) {
        return Some(value);
    }
    let mut rest = trimmed;
    while let Some(open) = rest.find("```") {
        let after = &rest[open + 3..];
        let Some(close) = after.find("```") else {
            break;
        };
        let fenced = &after[..close];
        let body = fenced
            .strip_prefix("json")
            .or_else(|| fenced.strip_prefix("JSON"))
            .unwrap_or(fenced)
            .trim();
        if let Ok(value @ Value::Object(_)) = serde_json::from_str(body) {
            return Some(value);
        }
        rest = &after[close + 3..];
    }
    let start = trimmed.find('{')?;
    let end = trimmed.rfind('}')?;
    (start < end)
        .then(|| serde_json::from_str(&trimmed[start..=end]).ok())
        .flatten()
}

/// 宽松读取对象数组(忽略非对象元素)。
fn object_list(value: Option<&Value>) -> Vec<&serde_json::Map<String, Value>> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .collect()
}

fn string_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn limit_list(items: Vec<String>) -> Vec<String> {
    items
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .take(30)
        .map(|s| clip(&s, 500))
        .collect()
}

fn clip(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_missing_fields_and_preserves_actual_files() {
        let r = parse(
            "{\"summary\":\"完成\"}",
            ReceiptStatus::Completed,
            vec!["a.rs".into()],
            None,
        );
        assert_eq!(r.status, ReceiptStatus::Completed);
        assert_eq!(r.files, ["a.rs"]);
        assert!(r.artifacts.is_empty() && r.issues.is_empty() && r.tests.is_none());
    }

    #[test]
    fn parses_json_fence() {
        let r = parse(
            "结果：\n```json\n{\"status\":\"partial\",\"summary\":\"部分完成\",\"tests\":null}\n```",
            ReceiptStatus::Failed,
            vec![],
            None,
        );
        assert_eq!(r.status, ReceiptStatus::Partial);
        assert_eq!(r.summary, "部分完成");
    }

    #[test]
    fn non_json_still_returns_body_and_reason() {
        let r = parse(
            "已经读取三个文件，但没有找到配置。",
            ReceiptStatus::Failed,
            vec!["src/lib.rs".into()],
            Some("网络中断"),
        );
        assert_eq!(r.status, ReceiptStatus::Failed);
        assert_eq!(r.files, ["src/lib.rs"]);
        assert!(r.summary.contains("没有找到配置"));
        assert!(r.issues.iter().any(|s| s.contains("网络中断")));
    }

    #[test]
    fn enforces_receipt_limits() {
        let input = format!(
            "{{\"summary\":\"{}\",\"issues\":[{}]}}",
            "摘".repeat(4100),
            vec!["\"x\""; 35].join(",")
        );
        let r = parse(&input, ReceiptStatus::Completed, vec![], None);
        assert_eq!(r.summary.chars().count(), 4000);
        assert_eq!(r.issues.len(), 30);
    }
}
