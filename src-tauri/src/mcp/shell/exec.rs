//! shell 执行:进程启动、超时、输出解码/截断/落盘与审计。

use std::path::Path;
use std::time::Duration;

use crate::mcp::safety::truncate_head_tail;

use super::ExecCtl;
use super::background::{self, PendingOutput};
use super::breaker;
use super::kill::kill_tree;
use super::policy::{EXEC_TIMEOUT, MAX_OUTPUT_CHARS, TRUST_EXEC_TIMEOUT, clamp_timeout, validate};
use super::stream_reader::{drain_with_timeout, save_full_output, spawn_capture};
use super::support::{compose_line, decode_output, display_path, needs_line_mode, resolve_cwd};

/// 一次命令执行的结果 —— 工具层据此判定成功/失败,并把回显与输出交给模型。
#[derive(Debug, Clone)]
pub struct ShellOutcome {
    /// 首行回显(`[exit=N · 耗时 · cwd] 实际命令行`)+ 输出正文
    pub text: String,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    /// 前台超时后转入后台的任务 id;普通前台结束为 None。
    pub task_id: Option<String>,
}

impl ShellOutcome {
    /// 后台移交本身算成功;其余仅「未超时且退出码为 0」算成功。
    pub fn success(&self) -> bool {
        self.task_id.is_some() || (!self.timed_out && self.exit_code == Some(0))
    }
}

/// 校验 + 执行白名单命令。
/// 不限目录:`cwd` 可为任意已存在目录(缺省为会话工作区根,绑定项目时为项目目录)。
/// `ctl.timeout_secs` 由调用方显式指定(夹到 [1, 900]),None 用 `EXEC_TIMEOUT`。
pub async fn run(
    cmd: &str,
    args: &[String],
    cwd: Option<&str>,
    session_id: Option<&str>,
    ctl: ExecCtl<'_>,
) -> Result<ShellOutcome, String> {
    reject_interactive(cmd, args)?;
    let root = crate::fs::paths::resolve_workspace_root(session_id)?;
    validate(cmd, args, &root)?;
    let dir = resolve_cwd(cwd, &root)?;
    let key = breaker::key(session_id, &compose_line(cmd, args));
    execute(cmd, args, EXEC_TIMEOUT, false, Some(&dir), ctl, &key).await
}

/// 完全信任模式(审批策略 = 完全访问):跳过白名单/解释器/元字符校验,直接执行任意命令。
/// 仍保留:空命令拒绝、执行超时、输出上限、审计日志。仅由 shell_whitelist_exec 在
/// 确认策略为 Full 后调用,不得在其他路径使用。
///
/// 命令含空白或 shell 操作符时按「整行命令」走 `cmd /c`(仅 Windows):
/// 与 shell 心智一致,支持管道/重定向/内建命令(del/copy/mkdir/set…);
/// 纯程序名(无空白)仍走 argv 直 exec,保持精确语义。
/// `cwd` 缺省为会话工作区根(绑定项目时为项目目录);任意已存在目录均可使用(仍写审计)。
pub async fn run_unrestricted(
    cmd: &str,
    args: &[String],
    cwd: Option<&str>,
    session_id: Option<&str>,
    ctl: ExecCtl<'_>,
) -> Result<ShellOutcome, String> {
    let cmd_trimmed = cmd.trim();
    if cmd_trimmed.is_empty() {
        return Err("命令不能为空".into());
    }
    reject_interactive(cmd_trimmed, args)?;
    let root = crate::fs::paths::resolve_workspace_root(session_id)?;
    let dir = resolve_cwd(cwd, &root)?;
    let line_mode = needs_line_mode(cmd_trimmed);
    let key = breaker::key(session_id, &compose_line(cmd_trimmed, args));
    execute(
        cmd_trimmed,
        args,
        TRUST_EXEC_TIMEOUT,
        line_mode,
        Some(&dir),
        ctl,
        &key,
    )
    .await
}

/// 交互式/常驻命令在 GUI 子进程里必然挂死,启动前直接拒绝(不占超时预算)。
fn reject_interactive(cmd: &str, args: &[String]) -> Result<(), String> {
    let reason = match super::policy::interactive_reason(cmd, args) {
        Some(r) => r,
        None => return Ok(()),
    };
    let cmd = cmd.trim();
    Err(format!(
        "命令 `{cmd}` 属于交互式/常驻程序({reason}),已拒绝执行:这类命令会等待终端输入或永不退出,在桌面应用里必然挂死。\n[提示] 请改用非交互参数(如 `tail -n 200 file`、`git --no-pager log`),或把长任务拆成可结束的短命令。"
    ))
}

/// 执行(已通过校验或为信任模式)。
/// `line_mode = true` 时把 cmd(+args)当作整行命令交给 shell;否则按 argv 直接 exec。
async fn execute(
    cmd: &str,
    args: &[String],
    default_timeout: Duration,
    line_mode: bool,
    cwd: Option<&Path>,
    ctl: ExecCtl<'_>,
    breaker_key: &str,
) -> Result<ShellOutcome, String> {
    use tokio::process::Command;

    // 同一命令连续超时 3 次 → 熔断本次调用,避免模型反复重试白等。
    if let Some(msg) = breaker::take_tripped(breaker_key) {
        return Err(msg);
    }
    // 实际超时 = min(单命令超时, 本轮总预算剩余);
    // 预算已用完时不再启动命令,避免「执行到一半被硬掐」。
    let mut exec_timeout = clamp_timeout(ctl.timeout_secs).unwrap_or(default_timeout);
    let mut budget_timeout = false;
    if let Some(deadline) = ctl.deadline {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            return Err("本轮总时长预算已用尽,命令未执行".into());
        }
        if remaining <= exec_timeout {
            exec_timeout = remaining;
            budget_timeout = true;
        }
    }

    let cmd_lower = cmd.to_lowercase();
    let is_builtin = matches!(
        cmd_lower.as_str(),
        "dir" | "type" | "echo" | "cd" | "where" | "set" | "chcp" | "vol" | "ver"
    );
    let line = compose_line(cmd, args);

    let mut command = if line_mode {
        shell_command(&line)
    } else if is_builtin && cfg!(windows) {
        let mut c = Command::new("cmd");
        c.arg("/c").arg(cmd);
        c
    } else {
        Command::new(cmd)
    };
    if !line_mode {
        command.args(args);
    }
    if let Some(dir) = cwd {
        command.current_dir(dir);
    }
    // 禁止弹出黑色控制台窗口:本应用是 GUI 进程,控制台子进程默认会新建窗口。
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    command
        .kill_on_drop(true)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    let cwd_display = cwd
        .map(display_path)
        .or_else(|| std::env::current_dir().ok().map(|p| display_path(&p)))
        .unwrap_or_else(|| "?".into());
    let dir = crate::paths::data_dir();
    let started = std::time::Instant::now();
    let pending = PendingOutput::create(&dir)?;
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => {
            pending.discard();
            crate::mcp::audit(
                &dir,
                "shell_exec",
                "whitelist-shell",
                cmd,
                &format!(
                    "ok=false stage=spawn exit=- ms={} line={line} cwd={cwd_display} err={e}",
                    started.elapsed().as_millis()
                ),
            );
            return Err(format!(
                "启动命令失败: {e}\n[cwd] {cwd_display}\n[cmd] {line}\n\
                 [提示] command 只能是程序名(如 git、dir、where),参数必须放进 args;\
                 需要管道/重定向/内建命令(del/copy/mkdir/set…)时,请在「完全信任」模式下把整行命令写入 command 且 args 留空"
            ));
        }
    };
    // 先接管管道再等待:命令退出后若仍有子进程占用 stdout/stderr,读取阶段限时收尾,
    // 避免 `output()` 一直等 EOF 造成工具挂死。
    let pid = child.id().unwrap_or(0);
    let progress = ctl.progress.clone();
    let err_task = spawn_capture(
        child.stderr.take(),
        progress.clone(),
        "stderr",
        Some(pending.tee()),
    );
    let out_task = spawn_capture(child.stdout.take(), progress, "stdout", Some(pending.tee()));
    // 等待三路竞争:正常结束 / 超时 / 用户取消。取消时主动杀进程树,并回填明确的「已取消」。
    let cancelled = async {
        match ctl.cancel {
            Some(c) => c.cancelled().await,
            None => std::future::pending::<()>().await,
        }
    };
    tokio::pin!(cancelled);
    let waited = {
        let wait = tokio::time::timeout(exec_timeout, child.wait());
        tokio::pin!(wait);
        tokio::select! {
            r = &mut wait => Some(r),
            _ = &mut cancelled => None,
        }
    };
    let status = match waited {
        // 取消不计入超时熔断:这是用户的主动行为,不是命令本身卡死。
        None => {
            kill_tree(pid).await;
            let _ = child.kill().await;
            pending.discard();
            let ms = started.elapsed().as_millis();
            crate::mcp::audit(
                &dir,
                "shell_exec",
                "whitelist-shell",
                cmd,
                &format!("ok=false stage=cancel exit=- ms={ms} line={line} cwd={cwd_display}"),
            );
            return Err(format!(
                "命令已取消(用户停止生成),已终止进程树\n[cmd] {line}"
            ));
        }
        Some(Ok(Ok(s))) => s,
        Some(Ok(Err(e))) => {
            pending.discard();
            crate::mcp::audit(
                &dir,
                "shell_exec",
                "whitelist-shell",
                cmd,
                &format!(
                    "ok=false stage=wait exit=- ms={} line={line} cwd={cwd_display} err={e}",
                    started.elapsed().as_millis()
                ),
            );
            return Err(format!(
                "等待命令结束失败: {e}\n[cwd] {cwd_display}\n[cmd] {line}"
            ));
        }
        Some(Err(_)) => {
            let ms = started.elapsed().as_millis();
            let trips = breaker::note_timeout(breaker_key);
            let budget_exhausted = ctl
                .deadline
                .is_some_and(|deadline| deadline <= std::time::Instant::now());
            if budget_timeout || budget_exhausted {
                // 总预算触发的超时仍维持原语义:杀进程树,不允许把任务泄漏到本轮之外。
                kill_tree(pid).await;
                let _ = child.kill().await;
                pending.discard();
                crate::mcp::audit(
                    &dir,
                    "shell_exec",
                    "whitelist-shell",
                    cmd,
                    &format!(
                        "ok=false stage=timeout exit=- ms={ms} line={line} cwd={cwd_display} trips={trips}"
                    ),
                );
                return Err(format!(
                    "命令执行超时({}s),已终止进程树\n[cmd] {line}\n\
                     [提示] 本轮总时长预算已耗尽;该命令可能在等待交互输入(如 more、确认框)或属于常驻进程(dev server / watch)",
                    exec_timeout.as_secs()
                ));
            }

            // 单命令前台等待超时:不杀进程,把 Child、采集任务与日志一起移交后台。
            let info = background::attach(
                pending,
                child,
                out_task,
                err_task,
                pid,
                line.clone(),
                started,
            );
            crate::mcp::audit(
                &dir,
                "shell_exec",
                "whitelist-shell",
                cmd,
                &format!(
                    "ok=true stage=background exit=- ms={ms} line={line} cwd={cwd_display} trips={trips} task_id={}",
                    info.task_id
                ),
            );
            let text = format!(
                "[running · 已转后台 · {ms}ms · cwd={cwd_display}] {line}\n\
                 task_id={}\noutput_path={}\ncursor={}\nelapsed_ms={ms}\n\
                 [提示] 前台等待超时({}s),命令仍在后台运行;请用 task_output 读取输出(省略 cursor 从头开始,续读传上次 next_cursor),直到返回终态;需要终止时用 task_stop。",
                info.task_id,
                display_path(&info.output_path),
                info.cursor,
                exec_timeout.as_secs()
            );
            return Ok(ShellOutcome {
                text,
                exit_code: None,
                timed_out: true,
                task_id: Some(info.task_id),
            });
        }
    };
    breaker::note_success(breaker_key);
    let stdout = drain_with_timeout(out_task).await;
    let stderr = drain_with_timeout(err_task).await;
    pending.discard();

    let duration_ms = started.elapsed().as_millis();
    let stdout = decode_output(&stdout);
    let stderr = decode_output(&stderr);
    let full = match (stdout.trim().is_empty(), stderr.trim().is_empty()) {
        (true, true) => "(无输出)".to_string(),
        (false, true) => stdout,
        (true, false) => format!("[stderr] {stderr}"),
        (false, false) => format!("{stdout}\n[stderr] {stderr}"),
    };
    // P9:超长输出完整落盘到 data/tmp/cmd,正文仍保留首尾;模型可再用 fs_read 续读全文。
    let total_chars = full.chars().count();
    let body = if total_chars > MAX_OUTPUT_CHARS {
        let mut b = truncate_head_tail(&full, MAX_OUTPUT_CHARS);
        match save_full_output(&dir, &full) {
            Some(p) => b.push_str(&format!(
                "\n[完整输出已保存] {}({total_chars} 字符;可用 fs_read 按 offset 分页读取)",
                display_path(&p)
            )),
            None => b.push_str(&format!(
                "\n[完整输出落盘失败] 原始 {total_chars} 字符,此处仅保留首尾"
            )),
        }
        b
    } else {
        full
    };
    let exit = status.code();
    let exit_label = exit.map(|c| c.to_string()).unwrap_or_else(|| "?".into());
    let mut text =
        format!("[exit={exit_label} · {duration_ms}ms · cwd={cwd_display}] {line}\n{body}");
    if exit != Some(0) {
        text.push_str(&format!(
            "\n[提示] 退出码 {exit_label} 表示命令失败:先读 stderr 定位原因;\
             同一命令连续失败 3 次请更换方案,不要重复重试"
        ));
    }

    crate::mcp::audit(
        &dir,
        "shell_exec",
        "whitelist-shell",
        cmd,
        &format!(
            "ok={} exit={exit_label} ms={duration_ms} line={line} cwd={cwd_display}",
            exit == Some(0)
        ),
    );
    Ok(ShellOutcome {
        text,
        exit_code: exit,
        timed_out: false,
        task_id: None,
    })
}

/// 整行命令交给系统 shell:Windows 用 `cmd /c`(raw_arg 避免 Rust 引号与 cmd 解析冲突),
/// 其余平台用 `sh -c`。
#[cfg(windows)]
fn shell_command(line: &str) -> tokio::process::Command {
    let mut c = tokio::process::Command::new("cmd");
    c.raw_arg(format!("/c {line}"));
    c
}

#[cfg(not(windows))]
fn shell_command(line: &str) -> tokio::process::Command {
    let mut c = tokio::process::Command::new("sh");
    c.arg("-c").arg(line);
    c
}
