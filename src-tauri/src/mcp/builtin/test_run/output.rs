use std::time::Instant;

use crate::mcp::shell::ShellOutcome;

use super::{CommandSpec, Kind, Runner};

// 给首尾截断标记留空间，摘要含标记也不超过 2048 字符。
const SUMMARY_CONTENT_CHARS: usize = 1984;

pub(super) fn format_outcome(
    out: ShellOutcome,
    spec: &CommandSpec,
    command: &str,
    duration_ms: u128,
) -> (String, bool) {
    if let Some(task_id) = out.task_id.as_deref() {
        let detail = format!(
            "task_id={task_id}\n[提示] 命令已转入后台；请使用 task_output 轮询，参数为 \
             {{\"task_id\":\"{task_id}\"}}，直到返回终态。"
        );
        return (
            render(
                "running",
                spec.runner,
                spec.kind,
                duration_ms,
                command,
                &detail,
                &out.text,
            ),
            true,
        );
    }
    let passed = out.success() && out.exit_code == Some(0);
    let exit = out
        .exit_code
        .map(|v| v.to_string())
        .unwrap_or_else(|| "?".into());
    let mut detail = format!("exit_code={exit}");
    if out.timed_out {
        detail.push_str("\ntimed_out=true");
    }
    (
        render(
            if passed { "passed" } else { "failed" },
            spec.runner,
            spec.kind,
            duration_ms,
            command,
            &detail,
            &out.text,
        ),
        passed,
    )
}

pub(super) fn preflight_failure(
    runner: Runner,
    kind: Kind,
    started: Instant,
    error: String,
) -> (String, bool) {
    (
        render(
            "failed",
            runner,
            kind.resolved(),
            started.elapsed().as_millis(),
            "(未执行)",
            "",
            &error,
        ),
        false,
    )
}

pub(super) fn is_cancelled_error(error: &str) -> bool {
    error.contains("命令已取消")
        || error.contains("用户停止生成")
        || error.contains("总时长预算已用尽")
        || error.contains("总时长预算已用完")
}

pub(super) fn render(
    status: &str,
    runner: Runner,
    kind: Kind,
    duration_ms: u128,
    command: &str,
    detail: &str,
    output: &str,
) -> String {
    let (output, saved_hints) = clean_shell_output(output);
    let summary = summarize(&output);
    let mut text = format!(
        "[test_run] status={status} runner={} kind={} duration_ms={duration_ms}\n[command] {command}",
        runner.as_str(),
        kind.as_str()
    );
    if !detail.is_empty() {
        text.push('\n');
        text.push_str(detail);
    }
    if !summary.trim().is_empty() {
        text.push_str("\n[summary]\n");
        text.push_str(&summary);
    }
    for hint in saved_hints {
        text.push('\n');
        text.push_str(&hint);
    }
    text
}

/// 移除 shell 回显；完整输出路径提示独立保留，二次截断也不会丢路径。
pub(super) fn clean_shell_output(text: &str) -> (String, Vec<String>) {
    let body = match text.split_once('\n') {
        Some((first, rest)) if first.starts_with("[exit=") => rest,
        _ => text,
    };
    let mut lines = Vec::new();
    let mut hints = Vec::new();
    for line in body.lines() {
        if line.contains("[完整输出已保存]") || line.contains("[完整输出落盘失败]") {
            hints.push(line.to_string());
        } else {
            lines.push(line);
        }
    }
    (lines.join("\n"), hints)
}

pub(super) fn summarize(text: &str) -> String {
    crate::mcp::safety::truncate_head_tail(text, SUMMARY_CONTENT_CHARS)
}
