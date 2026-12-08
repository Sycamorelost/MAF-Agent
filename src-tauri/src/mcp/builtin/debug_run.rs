//! `debug_run`:把「复现 → 取证 → 假设表」编排成一条可重复的调试链。
//!
//! 只执行用户批准的复现命令(工具本身在 WRITE_TOOL_NAMES 中,走人工审批),
//! 然后可选地采集本机 dev server 的渲染证据;不自动改代码。

use serde_json::{Value, json};

use crate::mcp::shell::ExecCtl;

const HYPOTHESIS_TABLE: &str = r#"## 假设表(未列出的假设不得直接改代码)
| 假设 | 支持证据 | 排除证据 | 下一步探针 |
| --- | --- | --- | --- |
| (把你最先怀疑的原因写成一句可验证的话) | (来自上面的命令输出/控制台/截图) | (已排除的对照事实) | (下一条最小命令) |

## 纪律
- 一次只验证一个假设;改完立即用**同一条**复现命令重跑。
- 同一失败签名连续 2 次原样重派/重试即停止,换探针而不是继续重试。
- 汇报必须包含:复现命令、退出码、关键错误签名、修复前后对比;没有证据不得声称已修复。"#;

pub(super) async fn exec(
    args: &Value,
    session_id: Option<&str>,
    ctl: ExecCtl<'_>,
) -> (String, bool) {
    let command = args
        .get("command")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    if command.is_empty() {
        return (
            "debug_run 需要 command:先给出逐字可跑的复现命令(优先单文件测试,如 `npm test -- src/a.test.ts`)".into(),
            false,
        );
    }
    let mut shell_args = json!({ "command": command, "timeout_secs": 180 });
    if let Some(cwd) = args.get("cwd").and_then(Value::as_str).map(str::trim)
        && !cwd.is_empty()
    {
        shell_args["cwd"] = json!(cwd);
    }
    let (output, ok) = super::shell::exec(&shell_args, true, session_id, ctl).await;

    let mut parts = vec![
        "[debug_run] 复现命令已执行".to_string(),
        format!("[command] {command}"),
        format!(
            "[result] {}",
            if ok {
                "通过(缺陷未复现:命令本身可能不对,或问题已不存在)"
            } else {
                "失败(已复现或命令错误,下一步先读签名)"
            }
        ),
    ];
    if let Some(sig) = signature(&output) {
        parts.push(format!("[signature] {sig}"));
    }
    parts.push("--- 命令输出(尾部,便于对照) ---".into());
    parts.push(tail(&output, 3000));

    if let Some(url) = args
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let capture = args
            .get("capture")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        match crate::ui::preview_probe::probe(url, capture, session_id).await {
            Ok(report) => {
                parts.push("--- 渲染采集(console / 溢出 / 状态 / a11y) ---".into());
                parts.push(report.to_text());
            }
            Err(e) => parts.push(format!("[probe-error] {e}")),
        }
    } else {
        parts.push("[probe] 未提供 url;如需控制台错误与视口溢出,传 dev server 地址后重跑".into());
    }
    parts.push(HYPOTHESIS_TABLE.to_string());
    (parts.join("\n"), true)
}

/// 从输出里提取第一行错误签名(去掉时间戳等易变前缀的粗粒度归一)。
fn signature(output: &str) -> Option<String> {
    output
        .lines()
        .map(str::trim)
        .find(|line| {
            let l = line.to_lowercase();
            let looks_error = l.contains("error")
                || l.contains("failed")
                || l.contains("panic")
                || l.contains("exception");
            if !looks_error || l.starts_with("at ") {
                return false;
            }
            // 过滤「0 errors」「no error」这类成功摘要,避免把通过运行当成失败证据
            !(l.contains("0 error") || l.contains("no error") || l.contains("error-free"))
        })
        .map(|line| line.chars().take(240).collect())
}

fn tail(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    text.chars().skip(count - max_chars).collect()
}
