//! 编码验证闭环:跟踪真实工具结果,避免把「已写代码」误报成「已验证」。

use std::collections::HashMap;

use serde_json::Value;

/// 调度层提供的一次真实工具执行结果。
pub(super) struct ToolObservation<'a> {
    pub name: &'a str,
    pub arguments: &'a Value,
    pub content: &'a str,
    pub ok: bool,
}

pub(super) fn observations(
    executions: &[crate::mcp::dispatcher::ToolExecution],
) -> Vec<ToolObservation<'_>> {
    executions
        .iter()
        .map(|e| ToolObservation {
            name: &e.tool_name,
            arguments: &e.arguments,
            content: &e.content,
            ok: e.ok,
        })
        .collect()
}

/// 一轮生成内的验证状态;成功验证只清除它之前的代码改动。
#[derive(Default)]
pub(super) struct VerificationState {
    dirty: bool,
    nudged: bool,
    pending_chunks: HashMap<String, bool>,
    failed_commands: HashMap<String, u8>,
    stop_notice: Option<String>,
}

impl VerificationState {
    pub(super) fn observe(&mut self, executions: &[ToolObservation<'_>]) {
        for exec in executions {
            if let Some(write_id) = exec.arguments.get("write_id").and_then(Value::as_str)
                && exec.name == "fs_write_finish"
                && exec.ok
                && self.pending_chunks.remove(write_id) == Some(true)
            {
                self.dirty = true;
            }
            if exec.name == "fs_write_begin" {
                let is_code = exec
                    .arguments
                    .get("path")
                    .and_then(Value::as_str)
                    .map(is_code_path)
                    .unwrap_or(false);
                if let Some(id) = exec.content.trim().lines().find_map(extract_write_id) {
                    self.pending_chunks.insert(id, is_code);
                }
            }
            if exec.ok && is_direct_code_write(exec.name, exec.arguments) {
                self.dirty = true;
            }
            if let Some(command) = verification_command(exec) {
                let running =
                    exec.content.contains("status=running") || exec.content.contains("[后台任务]");
                let cancelled = exec.content.contains("status=cancelled")
                    || exec.content.contains("用户停止生成")
                    || exec.content.contains("命令已取消");
                if running || cancelled {
                    continue;
                }
                if exec.ok {
                    self.failed_commands.remove(&command);
                    self.dirty = false;
                } else {
                    let count = self.failed_commands.entry(command.clone()).or_insert(0);
                    *count = count.saturating_add(1);
                    if *count >= 3 {
                        self.stop_notice = Some(format!(
                            "验证命令 `{command}` 已连续失败 {count} 次。停止重复执行该命令;请根据失败输出更换修复或验证方案,并向用户说明当前阻塞。"
                        ));
                    }
                }
            }
        }
    }

    /// 改码后尚未成功验证,且本轮从未补过验证提醒。
    pub(super) fn needs_nudge(&self) -> bool {
        self.dirty && !self.nudged
    }

    pub(super) fn mark_nudged(&mut self) {
        if self.dirty {
            self.nudged = true;
        }
    }

    pub(super) fn take_stop_notice(&mut self) -> Option<String> {
        self.stop_notice.take()
    }

    pub(super) fn nudge_message() -> String {
        "你已成功修改代码,但之后尚未运行成功的验证。结束前必须先调用 test_run,或用 shell_exec 运行对应的测试/类型检查/构建;失败则根据输出修复。只补验证与必要修复,不要重复正文。"
            .into()
    }
}

fn extract_write_id(line: &str) -> Option<String> {
    let start = line.find("write_id")?;
    let tail = &line[start + "write_id".len()..];
    let value: String = tail
        .trim_start_matches([' ', ':', '=', '"', '\''])
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect();
    (!value.is_empty()).then_some(value)
}

fn is_direct_code_write(name: &str, args: &Value) -> bool {
    if !matches!(name, "fs_write" | "fs_edit" | "fs_delete") {
        return false;
    }
    args.get("path")
        .and_then(Value::as_str)
        .map(is_code_path)
        .unwrap_or(false)
}

fn is_code_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    [
        ".rs", ".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".py", ".go", ".java", ".kt", ".kts",
        ".c", ".h", ".cc", ".cpp", ".cxx", ".hpp", ".cs", ".rb", ".php", ".swift", ".scala",
        ".vue", ".svelte", ".sql", ".sh", ".ps1", ".css", ".scss", ".less", ".html", ".toml",
        ".yaml", ".yml",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

/// 返回可归因的验证命令;普通 shell 命令不算验证。
fn verification_command(exec: &ToolObservation<'_>) -> Option<String> {
    if exec.name == "test_run" {
        let field = |key: &str| {
            exec.arguments
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or("auto")
        };
        let runner = field("runner");
        let kind = field("kind");
        let cwd = exec
            .arguments
            .get("cwd")
            .and_then(Value::as_str)
            .unwrap_or("");
        let extra = exec
            .arguments
            .get("args")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        return Some(format!("test_run:{cwd}:{runner}:{kind}:{extra}"));
    }
    if exec.name != "shell_exec" {
        return None;
    }
    let command = exec.arguments.get("command").and_then(Value::as_str)?;
    let args = exec
        .arguments
        .get("args")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default();
    let line = format!("{command} {args}").trim().to_string();
    let lower = line.to_ascii_lowercase();
    const VERIFY_MARKERS: &[&str] = &[
        " test",
        "pytest",
        "vitest",
        "jest",
        "cargo check",
        "cargo clippy",
        "cargo build",
        "go vet",
        "go build",
        "tsc",
        "npm run build",
        "pnpm build",
        "yarn build",
    ];
    (lower.starts_with("test ")
        || lower.starts_with("cargo test")
        || lower.starts_with("go test")
        || VERIFY_MARKERS.iter().any(|m| lower.contains(m)))
    .then_some(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn observe(state: &mut VerificationState, name: &str, args: Value, ok: bool) {
        state.observe(&[ToolObservation {
            name,
            arguments: &args,
            content: if ok { "ok" } else { "failed" },
            ok,
        }]);
    }

    #[test]
    fn code_write_requires_one_successful_verification() {
        let mut state = VerificationState::default();
        assert!(!state.needs_nudge());
        observe(&mut state, "fs_edit", json!({"path":"src/lib.rs"}), true);
        assert!(state.needs_nudge());
        state.mark_nudged();
        assert!(!state.needs_nudge());
        observe(
            &mut state,
            "shell_exec",
            json!({"command":"cargo","args":["test"]}),
            true,
        );
        assert!(!state.needs_nudge());
        // 每个 run 至多补一轮,后续改动也不重复提醒
        observe(&mut state, "fs_write", json!({"path":"src/next.ts"}), true);
        assert!(!state.needs_nudge());
    }

    #[test]
    fn failed_write_and_non_code_work_do_not_trigger() {
        let mut state = VerificationState::default();
        observe(&mut state, "fs_edit", json!({"path":"src/lib.rs"}), false);
        observe(&mut state, "fs_write", json!({"path":"报告.md"}), true);
        observe(&mut state, "todo_write", json!({}), true);
        assert!(!state.needs_nudge());
    }

    #[test]
    fn chunked_code_write_is_dirty_only_after_successful_finish() {
        let mut state = VerificationState::default();
        let begin_args = json!({"path":"src/large.rs"});
        state.observe(&[ToolObservation {
            name: "fs_write_begin",
            arguments: &begin_args,
            content: r#"{"write_id":"w-123"}"#,
            ok: true,
        }]);
        assert!(!state.needs_nudge());
        observe(
            &mut state,
            "fs_write_finish",
            json!({"write_id":"w-123"}),
            false,
        );
        assert!(!state.needs_nudge());
        observe(
            &mut state,
            "fs_write_finish",
            json!({"write_id":"w-123"}),
            true,
        );
        assert!(state.needs_nudge());
    }

    #[test]
    fn running_or_cancelled_verification_neither_passes_nor_counts_as_failure() {
        let mut state = VerificationState::default();
        observe(&mut state, "fs_edit", json!({"path":"src/lib.rs"}), true);
        let args = json!({"runner":"cargo","kind":"test"});
        state.observe(&[ToolObservation {
            name: "test_run",
            arguments: &args,
            content: "[test_run] status=running",
            ok: true,
        }]);
        assert!(state.needs_nudge());
        for _ in 0..3 {
            state.observe(&[ToolObservation {
                name: "test_run",
                arguments: &args,
                content: "[test_run] status=cancelled",
                ok: false,
            }]);
        }
        assert!(state.take_stop_notice().is_none());
    }

    #[test]
    fn three_identical_test_failures_escalate_once() {
        let mut state = VerificationState::default();
        for _ in 0..3 {
            observe(&mut state, "test_run", json!({"command":"npm test"}), false);
        }
        let notice = state.take_stop_notice().unwrap();
        assert!(notice.contains("3 次"));
        assert!(state.take_stop_notice().is_none());
    }
}
