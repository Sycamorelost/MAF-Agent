//! `test_run`：从固定模板生成测试、检查与构建命令，不接收任意 shell 命令。
mod output;
mod project;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use serde_json::Value;

use output::{format_outcome, is_cancelled_error, preflight_failure, render};
use project::{command_for, select_runner};

#[cfg(test)]
use crate::mcp::shell::ShellOutcome;
#[cfg(test)]
use output::{clean_shell_output, summarize};
#[cfg(test)]
use project::detected_runners;

const DEFAULT_TIMEOUT_SECS: u64 = 600;
const MAX_TIMEOUT_SECS: u64 = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Runner {
    Auto,
    Npm,
    Cargo,
    Pytest,
    Go,
}
impl Runner {
    fn parse(v: Option<&Value>) -> Result<Self, String> {
        match optional_text(v, "runner")?.unwrap_or("auto") {
            "auto" => Ok(Self::Auto),
            "npm" => Ok(Self::Npm),
            "cargo" => Ok(Self::Cargo),
            "pytest" => Ok(Self::Pytest),
            "go" => Ok(Self::Go),
            s => Err(format!(
                "不支持的 runner `{s}`；可选值:auto/npm/cargo/pytest/go"
            )),
        }
    }
    fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Npm => "npm",
            Self::Cargo => "cargo",
            Self::Pytest => "pytest",
            Self::Go => "go",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Auto,
    Test,
    Check,
    Build,
}
impl Kind {
    fn parse(v: Option<&Value>) -> Result<Self, String> {
        match optional_text(v, "kind")?.unwrap_or("auto") {
            "auto" => Ok(Self::Auto),
            "test" => Ok(Self::Test),
            "check" => Ok(Self::Check),
            "build" => Ok(Self::Build),
            s => Err(format!("不支持的 kind `{s}`；可选值:auto/test/check/build")),
        }
    }
    fn resolved(self) -> Self {
        if self == Self::Auto { Self::Test } else { self }
    }
    fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Test => "test",
            Self::Check => "check",
            Self::Build => "build",
        }
    }
}

struct Request {
    cwd: Option<String>,
    runner: Runner,
    kind: Kind,
    extra: Vec<String>,
    timeout_secs: u64,
}
#[derive(Debug)]
struct CommandSpec {
    runner: Runner,
    kind: Kind,
    program: &'static str,
    argv: Vec<String>,
}
impl CommandSpec {
    fn line(&self) -> String {
        std::iter::once(self.program)
            .chain(self.argv.iter().map(String::as_str))
            .map(display_arg)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct FailureKey {
    session: Option<String>,
    cwd: PathBuf,
    runner: Runner,
    kind: Kind,
    args: Vec<String>,
}
#[derive(Default)]
struct FailureTracker {
    counts: HashMap<FailureKey, u8>,
}
impl FailureTracker {
    fn is_blocked(&self, key: &FailureKey) -> bool {
        self.counts.get(key).is_some_and(|n| *n >= 3)
    }
    fn note_failure(&mut self, key: &FailureKey) {
        let count = self.counts.entry(key.clone()).or_insert(0);
        *count = count.saturating_add(1).min(3);
    }
    fn note_success(&mut self, key: &FailureKey) {
        self.counts.remove(key);
    }
}
fn failure_tracker() -> &'static Mutex<FailureTracker> {
    static TRACKER: OnceLock<Mutex<FailureTracker>> = OnceLock::new();
    TRACKER.get_or_init(|| Mutex::new(FailureTracker::default()))
}

/// 公共执行入口；调用方负责审批与路由。
pub(super) async fn exec(
    args: &Value,
    session_id: Option<&str>,
    ctl: crate::mcp::shell::ExecCtl<'_>,
) -> (String, bool) {
    let started = Instant::now();
    let req = match parse_request(args) {
        Ok(v) => v,
        Err(e) => return preflight_failure(Runner::Auto, Kind::Test, started, e),
    };
    let kind = req.kind.resolved();
    let root = match crate::fs::paths::resolve_workspace_root(session_id) {
        Ok(v) => v,
        Err(e) => return preflight_failure(req.runner, kind, started, e),
    };
    let dir = match crate::mcp::shell::resolve_cwd(req.cwd.as_deref(), &root) {
        Ok(v) => v,
        Err(e) => return preflight_failure(req.runner, kind, started, e),
    };
    let runner = match select_runner(&dir, req.runner) {
        Ok(v) => v,
        Err(e) => return preflight_failure(req.runner, kind, started, e),
    };
    let spec = match command_for(&dir, runner, kind, &req.extra) {
        Ok(v) => v,
        Err(e) => return preflight_failure(runner, kind, started, e),
    };
    let command = spec.line();
    let key = FailureKey {
        session: session_id.map(str::to_string),
        cwd: dir,
        runner,
        kind,
        args: req.extra.clone(),
    };
    if failure_tracker()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_blocked(&key)
    {
        return (
            render(
                "failed",
                runner,
                kind,
                started.elapsed().as_millis(),
                &command,
                "",
                "已连续失败3次，请更换方案；本次未执行命令。",
            ),
            false,
        );
    }
    let mut ctl = ctl;
    // 仅覆盖超时，取消、整轮 deadline 和流式进度回调均原样保留。
    ctl.timeout_secs = Some(req.timeout_secs);
    let result = crate::mcp::shell::run_unrestricted(
        spec.program,
        &spec.argv,
        req.cwd.as_deref(),
        session_id,
        ctl,
    )
    .await;
    let duration_ms = started.elapsed().as_millis();
    match result {
        Ok(out) => {
            // 后台移交只是 running，不代表测试成功；不计失败，也不清零。
            if out.task_id.is_none() {
                let mut tracker = failure_tracker().lock().unwrap_or_else(|e| e.into_inner());
                if out.success() && out.exit_code == Some(0) {
                    tracker.note_success(&key);
                } else {
                    tracker.note_failure(&key);
                }
            }
            format_outcome(out, &spec, &command, duration_ms)
        }
        Err(e) => {
            let cancelled = is_cancelled_error(&e);
            if !cancelled {
                failure_tracker()
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .note_failure(&key);
            }
            let status = if cancelled { "cancelled" } else { "failed" };
            (
                render(status, runner, kind, duration_ms, &command, "", &e),
                false,
            )
        }
    }
}

fn parse_request(args: &Value) -> Result<Request, String> {
    if args.get("command").is_some() {
        return Err("test_run 不接受 command 参数；命令由 runner 与 kind 固定生成".into());
    }
    let runner = Runner::parse(args.get("runner"))?;
    let kind = Kind::parse(args.get("kind"))?;
    let cwd = optional_text(args.get("cwd"), "cwd")?
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let extra = match args.get("args") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| "args 必须是字符串数组；不接受数字、对象或嵌套数组".to_string())
            })
            .collect::<Result<Vec<_>, _>>()?,
        Some(_) => return Err("args 必须是字符串数组，用于追加到固定命令之后".into()),
    };
    let timeout_secs = match args.get("timeout_secs") {
        None | Some(Value::Null) => DEFAULT_TIMEOUT_SECS,
        Some(v) => v
            .as_u64()
            .ok_or_else(|| "timeout_secs 必须是非负整数(秒)".to_string())?,
    }
    .clamp(1, MAX_TIMEOUT_SECS);
    Ok(Request {
        cwd,
        runner,
        kind,
        extra,
        timeout_secs,
    })
}

fn optional_text<'a>(v: Option<&'a Value>, name: &str) -> Result<Option<&'a str>, String> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.trim())),
        Some(_) => Err(format!("{name} 必须是字符串")),
    }
}

fn display_arg(arg: &str) -> String {
    if arg.is_empty() || arg.chars().any(char::is_whitespace) {
        format!("\"{}\"", arg.replace('"', "\\\""))
    } else {
        arg.to_string()
    }
}

#[cfg(test)]
mod tests {
    // 子模块可直接测试纯 helper，无需真实执行测试命令。
    include!("test_run_tests.rs");
}
