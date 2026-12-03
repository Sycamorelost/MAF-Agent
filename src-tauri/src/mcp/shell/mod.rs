//! 内置 shell 执行内核。
//!
//! 安全模型(逐层):
//! 1. 命令必须在只读白名单内,解释器 / 脚本宿主一律拒绝;
//! 2. 命令名与参数禁止 shell 元字符(NUL/CR/LF/&/|/>/</^/%/!);
//! 3. 只读命令的参数不限目录、不设文件名黑名单(无沙箱);
//! 4. 单命令前台超时转为可轮询的后台任务;总预算耗尽或用户取消仍终止进程树;
//! 5. 输出按字符安全截断(避免 UTF-8 边界 panic)并写审计。
//!
//! 注意:以上 1-3 层仅约束 `run()`(非完全信任模式)。审批策略为「完全信任」时
//! 由 `shell_whitelist_exec` / dispatcher 改走 `run_unrestricted`,只保留空命令拒绝、
//! 600s 超时、输出截断与审计 —— 白名单 / 解释器硬拒 / 元字符限制全部不生效。
//!
//! 交互式/常驻命令(编辑器、分页器、`tail -f` 等)在两种模式下都会在启动前被拒绝,
//! 同一命令连续超时 3 次后触发熔断(见 `breaker.rs`)。
//!
//! 职责拆分:
//! - `policy.rs`:白名单/元字符/危险模式常量与 `validate`、超时夹取、交互式检测、args 解析;
//! - `exec.rs`:进程执行、超时、输出解码/截断/落盘与审计;
//! - `breaker.rs`:同一命令连续超时的熔断计数。

mod background;
mod breaker;
mod exec;
mod kill;
mod policy;
mod stream_reader;
mod support;

#[cfg(test)]
mod tests;

/// 增量输出回调:仅用于展示(可能含替换字符),不影响最终结果解码。
pub type ProgressFn = std::sync::Arc<dyn Fn(&str) + Send + Sync>;

/// 一次 shell 执行的附加控制:进度回调 / 取消 / 超时覆盖 / 整轮预算截止。
#[derive(Clone, Default)]
pub struct ExecCtl<'a> {
    pub progress: Option<ProgressFn>,
    pub cancel: Option<&'a crate::cancel::CancelFlag>,
    pub timeout_secs: Option<u64>,
    /// 本轮对话总预算截止时刻:命令实际超时不得超过剩余量。
    pub deadline: Option<std::time::Instant>,
}

#[allow(unused_imports)]
pub(crate) use background::{
    TaskOutput, TaskStatus, TaskStopped, output as task_output, stop as task_stop,
};
#[allow(unused_imports)]
pub use exec::{ShellOutcome, run, run_unrestricted};
pub(crate) use kill::kill_tree;
#[allow(unused_imports)]
pub use policy::{
    EXEC_TIMEOUT, FORBIDDEN_CMDS, GIT_READ_ONLY, PATH_CMDS, READ_ONLY_CMDS, TRUST_EXEC_TIMEOUT,
    dangerous_pattern, parse_shell_args, validate,
};
// 测试复用的内部 helper(不扩大为 pub)。
#[allow(unused_imports)]
pub(crate) use policy::MAX_OUTPUT_CHARS;
#[allow(unused_imports)]
pub(crate) use stream_reader::{
    CAPTURE_CAP, OutputTee, drain_with_timeout, save_full_output, spawn_capture,
};
#[allow(unused_imports)]
pub(crate) use support::{decode_output, resolve_cwd};
