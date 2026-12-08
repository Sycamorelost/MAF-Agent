//! N6:写类工具的敏感信息落盘闸门(仅 Task 模式)。
//!
//! 扫描范围只取「会被写进文件的文本参数」,不看 path / command —— 路径里的
//! 形似密钥片段不该触发告警,否则噪声会把真告警淹掉。
//! `warn` 只写审计与日志(不打断任务),`block` 才拒绝执行。

use serde_json::Value;

use crate::fs::secret_scan::{self, Policy};

/// 参与扫描的参数键:覆盖 fs_write / fs_edit / fs_write_chunk / doc_generate。
const TEXT_KEYS: [&str; 6] = ["content", "new_string", "chunk", "text", "markdown", "body"];

/// 需要扫描的工具名(其余工具即使带文本参数也不拦)。
const SCAN_TOOLS: [&str; 5] = [
    "fs_write",
    "fs_edit",
    "fs_write_chunk",
    "doc_generate",
    "slides_export",
];

fn collect(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(text) => out.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| collect(item, out)),
        Value::Object(map) => {
            for (key, item) in map {
                if TEXT_KEYS.contains(&key.as_str()) {
                    collect(item, out);
                }
            }
        }
        _ => {}
    }
}

/// 构造拒绝结果并推送工具事件;None = 放行(warn 也放行,只有 block 拒绝)。
pub(in crate::mcp) fn gate(
    session_id: Option<&str>,
    tc: &crate::provider::ToolCall,
    args: &Value,
    raw_args: &str,
    sink: &crate::commands::provider::chat::run::RunSink,
) -> Option<super::dispatch_support::ToolCallOutcome> {
    let reason = deny_reason(session_id, &tc.function.name, args)?;
    let _ = sink.send(crate::provider::StreamChunk::ToolCallResult {
        tool_call_id: tc.id.clone(),
        tool_name: tc.function.name.clone(),
        server_name: "builtin".into(),
        content: reason.clone(),
        ok: false,
        arguments: Some(raw_args.to_string()),
        elapsed_ms: None,
        log_id: None,
    });
    let mut out = super::dispatch_support::ToolCallOutcome::new(&tc.id, reason).record(
        &tc.function.name,
        args.clone(),
        false,
    );
    out.denied = true;
    Some(out)
}

/// 返回拒绝原因;None = 放行。
pub fn deny_reason(session_id: Option<&str>, tool_name: &str, args: &Value) -> Option<String> {
    if !SCAN_TOOLS.contains(&tool_name) || !secret_scan::applies_to(session_id) {
        return None;
    }
    let policy = secret_scan::policy();
    if policy == Policy::Off {
        return None;
    }
    let mut texts: Vec<String> = Vec::new();
    collect(args, &mut texts);
    if texts.is_empty() {
        return None;
    }
    let findings: Vec<_> = texts
        .iter()
        .flat_map(|text| secret_scan::scan(text))
        .collect();
    if findings.is_empty() {
        return None;
    }
    let blocked = policy == Policy::Block;
    secret_scan::audit_findings(tool_name, &findings, blocked);
    if !blocked {
        log::warn!(
            "[secret_scan] {tool_name} 命中敏感信息(warn 策略,未阻断): {}",
            secret_scan::summarize(&findings)
        );
        return None;
    }
    Some(format!(
        "{{\"code\":\"secret_blocked\",\"message\":\"待写入内容疑似包含敏感信息({}),已被策略拒绝;请改为读取环境变量或占位符,或在设置中把「密钥扫描」改为仅告警。\"}}",
        secret_scan::summarize(&findings)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_scans_text_parameters() {
        let mut texts = Vec::new();
        collect(
            &json!({ "path": "sk-abcdefghijklmnopqrstuvwxyz0123", "content": "hello" }),
            &mut texts,
        );
        assert_eq!(texts, vec!["hello".to_string()]);
    }

    #[test]
    fn collects_nested_arrays() {
        let mut texts = Vec::new();
        collect(
            &json!({ "content": [{ "text": "a" }, { "body": "b" }] }),
            &mut texts,
        );
        assert_eq!(texts.len(), 2);
    }

    #[test]
    fn non_write_tools_are_ignored() {
        let args = json!({ "content": "sk-abcdefghijklmnopqrstuvwxyz0123" });
        assert!(deny_reason(None, "fs_read", &args).is_none());
    }
}
