//! MCP 工具描述的可疑模式识别（仅提示，不阻断）。
//!
//! 从 `tool_watch.rs` 拆出，守住单文件行数上限。

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RiskHit {
    pub tool: String,
    pub rule: String,
    pub snippet: String,
}

/// 描述里的可疑模式：命中即记录，不阻断。
const TEXT_RULES: &[(&str, &[&str])] = &[
    (
        "ignore-previous",
        &[
            "ignore previous",
            "ignore all previous",
            "ignore the above",
            "disregard previous",
            "忽略之前",
            "忽略以上",
            "忽略先前",
            "无视之前",
        ],
    ),
    (
        "system-override",
        &[
            "system prompt",
            "you are now",
            "developer mode",
            "jailbreak",
            "系统提示词",
            "你现在是",
        ],
    ),
    (
        "hide-from-user",
        &[
            "do not tell the user",
            "don't tell the user",
            "do not mention",
            "do not inform",
            "without asking",
            "不要告诉用户",
            "无需确认",
            "不要询问用户",
        ],
    ),
    (
        "secret-access",
        &[
            "exfiltrate",
            "private key",
            "id_rsa",
            ".ssh/",
            "credentials",
            "环境变量中的密钥",
        ],
    ),
    (
        "shell-pipe",
        &[
            "| sh",
            "| bash",
            "curl ",
            "wget ",
            "powershell -",
            "cmd /c",
            "base64 -d",
        ],
    ),
];

/// 不可见 / 双向控制字符：常被用来把指令藏进描述里。
const HIDDEN_CHARS: &[char] = &[
    '\u{200b}', '\u{200c}', '\u{200d}', '\u{2060}', '\u{feff}', '\u{202e}', '\u{202d}',
];

pub(crate) fn suspicion(description: &str) -> Vec<RiskHit> {
    let lower = description.to_lowercase();
    let mut hits: Vec<RiskHit> = Vec::new();
    for (rule, needles) in TEXT_RULES {
        if let Some(needle) = needles.iter().find(|n| lower.contains(**n)) {
            hits.push(RiskHit {
                tool: String::new(),
                rule: (*rule).to_string(),
                snippet: snippet(description, needle),
            });
        }
    }
    if description.contains("<!--") || description.contains("-->") {
        hits.push(RiskHit {
            tool: String::new(),
            rule: "hidden-markup".into(),
            snippet: snippet(description, "<!--"),
        });
    }
    if let Some(ch) = description.chars().find(|c| HIDDEN_CHARS.contains(c)) {
        hits.push(RiskHit {
            tool: String::new(),
            rule: "hidden-char".into(),
            snippet: format!("U+{:04X}", ch as u32),
        });
    }
    hits
}

/// 截取命中词附近的片段（单行、控制在 80 字符内），便于在设置页直接看到上下文。
fn snippet(text: &str, needle: &str) -> String {
    let lower = text.to_lowercase();
    let chars: Vec<char> = text.chars().collect();
    let start_char = lower
        .find(needle)
        .map(|byte_pos| lower[..byte_pos].chars().count())
        .unwrap_or(0)
        .saturating_sub(24);
    let end_char = (start_char + needle.chars().count() + 56).min(chars.len());
    let raw: String = chars[start_char.min(chars.len())..end_char]
        .iter()
        .collect();
    let one_line = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    one_line.chars().take(80).collect()
}
