//! `math_run`：在会话工作区内执行数学建模/统计脚本（Python / R）。
//!
//! 与 `shell_exec` 的差别是「可复现 + 可留痕」：运行前固定随机种子、拦截 Python 层
//! 网络、超时限定 30–300s、输出截断并完整落盘、产物统一写入
//! `<工作区>/.math_run/<run_id>/`。依赖缺失只报缺口（如「缺少 scipy」），不自动安装；
//! 同一脚本连续失败 3 次即拒绝重试，对应「最多自动修复 2 轮」的上限。
//!
//! 模块拆分：`runners` 放解释器侧运行器，`sandbox` 负责路径校验与运行目录。

mod runners;
mod sandbox;
mod strikes;
#[cfg(test)]
mod tests;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::time::Instant;

use serde_json::Value;

use crate::mcp::safety::truncate_head_tail;
use crate::mcp::shell::{ExecCtl, ShellOutcome};

#[cfg(test)]
use sandbox::find_python;
use sandbox::{Plan, prepare};
use strikes::{note_failure, note_success, strike_count};

const DEFAULT_TIMEOUT_SECS: u64 = 120;
const MIN_TIMEOUT_SECS: u64 = 30;
const MAX_TIMEOUT_SECS: u64 = 300;
const DEFAULT_MAX_OUTPUT_CHARS: usize = 8_000;
const MIN_OUTPUT_CHARS: usize = 1_000;
const MAX_OUTPUT_CHARS: usize = 20_000;
/// Python / NumPy 的种子范围；超出会静默取模，这里直接拒绝以免「同种子不同结果」。
const MAX_SEED: u64 = u32::MAX as u64;

/// 限制区间。默认值是面向模型的公开口径；单测可缩到 1s / 32 字符验证边界行为。
#[derive(Clone, Copy)]
struct Limits {
    min_timeout_secs: u64,
    max_timeout_secs: u64,
    min_output_chars: usize,
    max_output_chars: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            min_timeout_secs: MIN_TIMEOUT_SECS,
            max_timeout_secs: MAX_TIMEOUT_SECS,
            min_output_chars: MIN_OUTPUT_CHARS,
            max_output_chars: MAX_OUTPUT_CHARS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Language {
    Python,
    R,
}

impl Language {
    fn parse(v: Option<&Value>) -> Result<Self, String> {
        match optional_text(v, "language")?
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            None | Some("python") | Some("py") => Ok(Self::Python),
            Some("r") | Some("rscript") => Ok(Self::R),
            Some(s) => Err(format!("不支持的 language `{s}`；可选值:python/r")),
        }
    }
    fn as_str(self) -> &'static str {
        if self == Self::Python { "python" } else { "r" }
    }
}

#[derive(Debug)]
struct RawRequest {
    language: Language,
    script_path: Option<String>,
    code: Option<String>,
    inputs: Vec<String>,
    seed: u64,
    timeout_secs: u64,
    max_output_chars: usize,
}

/// 解析并夹紧参数；脚本来源、输入路径的工作区校验留给 `prepare`（需要 root）。
fn parse_request(args: &Value, limits: Limits) -> Result<RawRequest, String> {
    let language = Language::parse(args.get("language"))?;
    let script_path = optional_text(args.get("script_path"), "script_path")?
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let code = optional_text(args.get("code"), "code")?
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    match (&script_path, &code) {
        (Some(_), Some(_)) => return Err("script_path 与 code 只能二选一".into()),
        (None, None) => {
            return Err(
                "需要 script_path 或 code 之一：已有脚本文件传路径，临时脚本直接传代码".into(),
            );
        }
        _ => {}
    }
    let inputs = match args.get("inputs") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|v| {
                v.as_str()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| "inputs 必须是字符串数组（工作区内的输入文件路径）".to_string())
            })
            .collect::<Result<Vec<_>, _>>()?,
        Some(_) => return Err("inputs 必须是字符串数组".into()),
    };
    let seed = match args.get("seed") {
        None | Some(Value::Null) => 0,
        Some(v) => v
            .as_u64()
            .ok_or_else(|| "seed 必须是 0 到 4294967295 之间的整数".to_string())?,
    };
    if seed > MAX_SEED {
        return Err(format!(
            "seed 超出范围（{seed}）；Python/NumPy 随机种子只接受 0..={MAX_SEED}"
        ));
    }
    let lo = limits.min_timeout_secs.max(1);
    let hi = limits.max_timeout_secs.max(lo);
    let timeout_secs = match args.get("timeout_secs") {
        None | Some(Value::Null) => DEFAULT_TIMEOUT_SECS,
        Some(v) => v
            .as_u64()
            .ok_or_else(|| "timeout_secs 必须是非负整数（秒）".to_string())?,
    }
    .clamp(lo, hi);
    let out_lo = limits.min_output_chars.max(1);
    let out_hi = limits.max_output_chars.max(out_lo);
    let max_output_chars = match args.get("max_output_chars") {
        None | Some(Value::Null) => DEFAULT_MAX_OUTPUT_CHARS.min(out_hi).max(out_lo),
        Some(v) => {
            v.as_u64()
                .ok_or_else(|| "max_output_chars 必须是正整数".to_string())? as usize
        }
    }
    .clamp(out_lo, out_hi);
    Ok(RawRequest {
        language,
        script_path,
        code,
        inputs,
        seed,
        timeout_secs,
        max_output_chars,
    })
}

/// 同一脚本的标识：只用语言 + 脚本内容/路径，不含种子，避免换种子绕过失败上限。
fn script_identity(language: Language, raw: &RawRequest) -> String {
    let mut hasher = DefaultHasher::new();
    match (&raw.script_path, &raw.code) {
        (Some(p), _) => p.hash(&mut hasher),
        (None, Some(c)) => c.hash(&mut hasher),
        _ => {}
    }
    format!("{}:{:x}", language.as_str(), hasher.finish())
}

/// 公共执行入口；审批与路由由 dispatcher 负责。
pub(super) async fn exec(
    args: &Value,
    session_id: Option<&str>,
    ctl: ExecCtl<'_>,
) -> (String, bool) {
    exec_with_limits(args, session_id, ctl, Limits::default()).await
}

async fn exec_with_limits(
    args: &Value,
    session_id: Option<&str>,
    ctl: ExecCtl<'_>,
    limits: Limits,
) -> (String, bool) {
    let started = Instant::now();
    let raw = match parse_request(args, limits) {
        Ok(v) => v,
        Err(e) => return rejected(Language::Python, started, &e),
    };
    let root = match crate::fs::paths::resolve_workspace_root(session_id) {
        Ok(v) => v,
        Err(e) => return rejected(raw.language, started, &e),
    };
    execute_plan(&root, raw, session_id, ctl).await
}

/// 已有工作区根时的执行主体；单测直接调用，避免依赖会话绑定。
async fn execute_plan(
    root: &Path,
    raw: RawRequest,
    session_id: Option<&str>,
    ctl: ExecCtl<'_>,
) -> (String, bool) {
    let started = Instant::now();
    let language = raw.language;
    let identity = script_identity(language, &raw);
    let key = format!("{}|{identity}", session_id.unwrap_or(""));
    let plan = match prepare(root, raw) {
        Ok(v) => v,
        Err(e) => return rejected(language, started, &e),
    };
    if strike_count(&key) >= 3 {
        return rejected(
            language,
            started,
            "同一脚本已连续失败 3 次，本次拒绝执行。请先读 stderr 定位原因并改写脚本（最多自动修复 2 轮）。",
        );
    }
    let work_dir = plan.work_dir.display().to_string();
    let mut ctl = ctl;
    ctl.timeout_secs = Some(plan.timeout_secs);
    let result = crate::mcp::shell::run_unrestricted(
        &plan.program,
        &plan.argv,
        Some(&work_dir),
        session_id,
        ctl,
    )
    .await;
    let duration_ms = started.elapsed().as_millis();
    match result {
        Ok(out) => {
            // math_run 不留后台进程：前台超时已移交后台，这里立即终止进程树。
            if out.timed_out && out.task_id.is_some() {
                if let Some(task_id) = out.task_id.as_deref() {
                    let _ = crate::mcp::shell::task_stop(task_id).await;
                }
                note_failure(&key);
                let detail = format!(
                    "timed_out=true\n[错误] 脚本执行超过 {}s，已终止进程树；请缩小计算规模或拆分步骤",
                    plan.timeout_secs
                );
                return (
                    render(&plan, "failed", None, duration_ms, &detail, &out.text),
                    false,
                );
            }
            let passed = out.success() && out.exit_code == Some(0);
            if passed {
                note_success(&key);
            } else {
                note_failure(&key);
            }
            format_outcome(&plan, out, duration_ms, passed)
        }
        Err(e) => {
            let cancelled = is_cancelled_error(&e);
            if !cancelled {
                note_failure(&key);
            }
            let status = if cancelled { "cancelled" } else { "failed" };
            (render(&plan, status, None, duration_ms, "", &e), false)
        }
    }
}

fn format_outcome(
    plan: &Plan,
    out: ShellOutcome,
    duration_ms: u128,
    passed: bool,
) -> (String, bool) {
    let exit = out
        .exit_code
        .map(|v| v.to_string())
        .unwrap_or_else(|| "?".into());
    let mut detail = format!("exit_code={exit}");
    if out.timed_out {
        detail.push_str("\ntimed_out=true");
    }
    if !passed {
        detail.push_str(
            "\n[提示] 先读 stderr 摘要定位原因并改写脚本；同一脚本连续失败 3 次将被拒绝（最多自动修复 2 轮）。",
        );
    }
    (
        render(
            plan,
            if passed { "ok" } else { "failed" },
            out.exit_code,
            duration_ms,
            &detail,
            &out.text,
        ),
        passed,
    )
}

fn is_cancelled_error(error: &str) -> bool {
    error.contains("命令已取消")
        || error.contains("用户停止生成")
        || error.contains("总时长预算已用尽")
        || error.contains("总时长预算已用完")
}

fn rejected(language: Language, started: Instant, error: &str) -> (String, bool) {
    (
        format!(
            "[math_run] status=rejected language={} duration_ms={}\n[error] {error}",
            language.as_str(),
            started.elapsed().as_millis()
        ),
        false,
    )
}

fn render(
    plan: &Plan,
    status: &str,
    exit: Option<i32>,
    duration_ms: u128,
    detail: &str,
    output: &str,
) -> String {
    let mut text = format!(
        "[math_run] status={status} language={} exit={} duration_ms={duration_ms}\n[work_dir] {}\n[script] {}\n[seed] {} · [timeout] {}s",
        plan.language.as_str(),
        exit.map(|v| v.to_string()).unwrap_or_else(|| "-".into()),
        plan.work_dir.display(),
        plan.script_label,
        plan.seed,
        plan.timeout_secs
    );
    if !detail.is_empty() {
        text.push('\n');
        text.push_str(detail);
    }
    let (body, note) = truncate_body(&plan.work_dir, output, plan.max_output_chars);
    if !body.trim().is_empty() {
        text.push_str("\n[output]\n");
        text.push_str(&body);
    }
    if let Some(note) = note {
        text.push('\n');
        text.push_str(&note);
    }
    text
}

/// 去掉 shell 的 `[exit=...]` 回显行，再按上限截断；截断时完整内容落 `output.log`。
fn truncate_body(work_dir: &Path, text: &str, limit: usize) -> (String, Option<String>) {
    let body = match text.split_once('\n') {
        Some((first, rest)) if first.starts_with("[exit=") => rest,
        _ => text,
    };
    let total = body.chars().count();
    if total <= limit {
        return (body.to_string(), None);
    }
    let head = truncate_head_tail(body, limit);
    let path = work_dir.join("output.log");
    let note = match std::fs::write(&path, body) {
        Ok(()) => format!(
            "[输出已截断] 原始 {total} 字符，完整内容已保存到 {}",
            path.display()
        ),
        Err(_) => format!("[输出已截断] 原始 {total} 字符，完整内容落盘失败"),
    };
    (head, Some(note))
}

fn optional_text<'a>(v: Option<&'a Value>, name: &str) -> Result<Option<&'a str>, String> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.trim())),
        Some(_) => Err(format!("{name} 必须是字符串")),
    }
}
