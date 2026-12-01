//! shell 安全策略:白名单、元字符、危险模式与命令校验。

use std::path::Path;
use std::time::Duration;

/// 不需要路径参数的只读命令。
pub const READ_ONLY_CMDS: &[&str] = &[
    "pwd", "date", "time", "echo", "hostname", "whoami", "uname", "df", "du", "free",
    // Windows cmd 内建:只读/无副作用(chcp 显示代码页、vol/ver 显示版本、set 列环境变量)
    "chcp", "vol", "ver", "set",
];

/// 接受路径参数的只读命令 —— 路径不限目录、不设文件名黑名单。
pub const PATH_CMDS: &[&str] = &[
    "ls",
    "dir",
    "cat",
    "type",
    "head",
    "tail",
    "find",
    "grep",
    "rg",
    "where",
    "where.exe",
];

/// git 只读子命令。
pub const GIT_READ_ONLY: &[&str] = &[
    "status",
    "log",
    "diff",
    "branch",
    "show",
    "remote",
    "stash list",
    "tag",
    "describe",
    "rev-parse",
    "name-rev",
    "merge-base",
    "for-each-ref",
    "ls-tree",
];

/// 解释器 / 脚本宿主 / shell —— 非完全信任模式下一律硬拒;
/// 完全信任模式走 `run_unrestricted`,不经过本表校验(见模块头注释)。
pub const FORBIDDEN_CMDS: &[&str] = &[
    "python",
    "python3",
    "py",
    "node",
    "nodejs",
    "deno",
    "bun",
    "perl",
    "ruby",
    "php",
    "powershell",
    "pwsh",
    "cmd",
    "cmd.exe",
    "bash",
    "sh",
    "zsh",
    "cscript",
    "wscript",
    "mshta",
    "rundll32",
    "regsvr32",
];

/// 命令名 / 参数中的 shell 元字符。
const METACHARS: &[char] = &['&', '|', '>', '<', '^', '%', '!', '\n', '\r'];

/// 高风险命令模式(完全信任模式下也需二次确认):系统破坏 / 数据丢失 / 不可逆操作。
/// 匹配命令名(忽略大小写)或整行命令中的关键片段。
const DANGEROUS_PATTERNS: &[&str] = &[
    "format ",  // 格式化磁盘
    "rm -rf /", // Linux 删根
    "rm -rf /*",
    "rm -rf ~", // 删家目录
    "rm -rf $",
    "del /q /s", // Windows 批量静默删除
    "del /f /s /q",
    "rmdir /s /q",     // Windows 递归删目录
    "shutdown",        // 关机/重启
    "reg delete",      // 删注册表
    "reg add",         // 写注册表(同样危险)
    "diskpart",        // 磁盘分区
    "cipher /w",       // 安全擦除空闲空间
    "chkdsk /f",       // 强制检查并修复(可能丢数据)
    "fsutil",          // 文件系统底层操作
    "bcdedit",         // 启动配置
    "taskkill /f /im", // 强制杀进程(批量)
];

/// 执行超时(受限白名单模式):只读命令正常远小于此,留足 git log 等慢操作余量。
pub const EXEC_TIMEOUT: Duration = Duration::from_secs(30);

/// 完全信任模式下的执行超时 —— 构建/测试/安装类操作耗时长,放宽到 10 分钟。
pub const TRUST_EXEC_TIMEOUT: Duration = Duration::from_secs(600);

/// 调用方可显式指定的超时区间(秒)。
pub const MIN_TIMEOUT_SECS: u64 = 1;
pub const MAX_TIMEOUT_SECS: u64 = 900;

/// 把调用方传入的 timeout_secs 夹到合法区间;None 原样返回。
pub fn clamp_timeout(secs: Option<u64>) -> Option<Duration> {
    secs.map(|s| Duration::from_secs(s.clamp(MIN_TIMEOUT_SECS, MAX_TIMEOUT_SECS)))
}

/// 会等待终端交互、在 GUI 子进程里必然挂死的命令(编辑/分页/监控/调试/常驻)。
const INTERACTIVE_CMDS: &[&str] = &[
    "vim", "vi", "nvim", "emacs", "nano", "less", "more", "top", "htop", "gdb", "nohup", "pause",
    "ssh", "ftp", "telnet",
];

/// 返回命中原因(用于错误提示)。`tail -f/-F/--follow` 单独判定。
pub fn interactive_reason(cmd: &str, args: &[String]) -> Option<&'static str> {
    let (name, argv) = cmd_and_args_for_check(cmd, args);
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let base = base.strip_suffix(".exe").unwrap_or(&base);
    if INTERACTIVE_CMDS.contains(&base) {
        return Some("交互式/常驻程序,会等待终端输入或永不退出");
    }
    if base == "tail" && argv.iter().any(|a| tail_follows(a)) {
        return Some("tail 跟随模式(-f/-F/--follow)永不退出");
    }
    None
}

/// 把可能携带整行命令的 `cmd` 拆成「命令名 + 其余参数」,再并入 args,供交互检测使用。
pub fn cmd_and_args_for_check(cmd: &str, args: &[String]) -> (String, Vec<String>) {
    let mut parts = cmd.split_whitespace();
    let name = parts.next().unwrap_or("").to_string();
    let mut rest: Vec<String> = parts.map(str::to_string).collect();
    rest.extend(args.iter().cloned());
    (name, rest)
}

/// `tail` 是否处于跟随模式:`-f` / `-F` / `--follow[=name]`,以及 `-nf`、`-100f` 等组合。
/// 只解析以 `-` 开头的参数,避免误伤文件名。
fn tail_follows(arg: &str) -> bool {
    if arg.starts_with("--") {
        return arg == "--follow" || arg.starts_with("--follow=");
    }
    let body = match arg.strip_prefix('-') {
        Some(b) if !b.is_empty() => b,
        _ => return false,
    };
    body.chars()
        .all(|c| c.is_ascii_digit() || c.is_ascii_alphabetic())
        && body.chars().any(|c| c == 'f' || c == 'F')
}

/// 单次输出上限(字符数)。
pub(crate) const MAX_OUTPUT_CHARS: usize = 32_000;

/// 解析模型传来的 `args`:数组逐项转字符串;字符串按单个参数接收并给出告警,
/// 避免此前 `filter_map(as_str)` 静默丢参导致「命令跑错却仍报成功」。
pub fn parse_shell_args(v: Option<&serde_json::Value>) -> (Vec<String>, Option<String>) {
    use serde_json::Value;
    match v {
        None => (Vec::new(), None),
        Some(Value::Array(items)) => {
            let mut out = Vec::with_capacity(items.len());
            let mut dropped = false;
            for item in items {
                match item {
                    Value::String(s) => out.push(s.clone()),
                    Value::Number(n) => out.push(n.to_string()),
                    Value::Bool(b) => out.push(b.to_string()),
                    Value::Null => dropped = true,
                    _ => dropped = true,
                }
            }
            let warn =
                dropped.then(|| "args 中的空值/嵌套对象已忽略;args 只能是字符串数组".to_string());
            (out, warn)
        }
        Some(Value::String(s)) => {
            if s.trim().is_empty() {
                (Vec::new(), None)
            } else {
                (
                    vec![s.clone()],
                    Some("args 以字符串传入,已按单个参数处理;多个参数请改成字符串数组".to_string()),
                )
            }
        }
        Some(_) => (
            Vec::new(),
            Some("args 类型非法(需字符串数组),已按无参数执行".to_string()),
        ),
    }
}

/// 危险命令检测(完全信任模式下也需二次确认)。
/// 把 cmd + args 拼成整行(空格分隔),忽略大小写匹配 DANGEROUS_PATTERNS。
/// 返回命中的危险模式描述,供前端展示确认理由。
pub fn dangerous_pattern(cmd: &str, args: &[String]) -> Option<&'static str> {
    let line = if args.is_empty() {
        cmd.trim().to_lowercase()
    } else {
        format!("{} {}", cmd.trim(), args.join(" ")).to_lowercase()
    };
    DANGEROUS_PATTERNS
        .iter()
        .copied()
        .find(|p| line.contains(p))
}

/// 纯校验(不执行),便于单测与防御性复核。`_root` 仅为兼容调用方保留,不再用于限制路径。
pub fn validate(cmd: &str, args: &[String], _root: &Path) -> Result<(), String> {
    let cmd_lower = cmd.trim().to_lowercase();
    if cmd_lower.is_empty() {
        return Err("命令不能为空".into());
    }
    // Layer 1:解释器 / shell 硬拒绝(优先级最高,不受审批模式影响)
    if FORBIDDEN_CMDS.contains(&cmd_lower.as_str()) {
        return Err(format!(
            "`{cmd}` 属于解释器/脚本宿主,禁止通过内置命令执行;如需运行请使用 MCP 工具并逐次审批\n\
             [提示] 当前为受限模式;确需运行解释器,请在 设置 → 授权 → 审批模式 切换为「完全信任」"
        ));
    }
    // Layer 2:元字符
    if cmd.contains(METACHARS) {
        return Err(
            "命令名包含 shell 元字符,已拒绝\n\
             [提示] 受限模式不支持管道/重定向/变量展开;请在「完全信任」模式下把整行命令写入 command,args 留空"
                .into(),
        );
    }
    if let Some(bad) = args.iter().find(|a| a.contains(METACHARS)) {
        return Err(format!(
            "参数包含 shell 元字符,已拒绝:`{bad}`\n\
             [提示] 受限模式不支持管道/重定向/变量展开;请在「完全信任」模式下把整行命令写入 command,args 留空"
        ));
    }
    // Layer 3:设备名
    if matches!(cmd_lower.as_str(), "con" | "prn" | "aux" | "nul") {
        return Err("使用保留设备名被拒绝".into());
    }
    // Layer 4:白名单分流
    if READ_ONLY_CMDS.contains(&cmd_lower.as_str()) {
        return Ok(());
    }
    if cmd_lower == "git" {
        let sub = args.first().map(String::as_str).unwrap_or("");
        if !GIT_READ_ONLY.contains(&sub) {
            return Err(format!(
                "git 子命令 `{sub}` 被禁止(仅允许 status/log/diff/branch/show/remote 等只读)"
            ));
        }
        return Ok(());
    }
    if PATH_CMDS.contains(&cmd_lower.as_str()) {
        return Ok(());
    }
    Err(format!(
        "命令 `{cmd}` 不在白名单内\n\
         [提示] 受限模式仅允许只读命令(git status/log/diff、dir、ls、type、where、grep 等),且 command 只能写程序名、参数必须放进 args;\
         如需执行该命令或使用整行命令(管道/重定向/内建命令),请在 设置 → 授权 → 审批模式 切换为「完全信任」"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn interactive_cmds_are_detected() {
        for cmd in ["vim", "nano", "top", "gdb", "nohup"] {
            assert!(
                interactive_reason(cmd, &[]).is_some(),
                "`{cmd}` 必须命中交互式黑名单"
            );
        }
        // 带路径 / .exe 后缀同样命中
        assert!(interactive_reason(r"C:\Windows\System32\more.exe", &[]).is_some());
    }

    #[test]
    fn tail_follow_is_detected_but_normal_tail_is_not() {
        assert!(interactive_reason("tail", &v(&["-f", "a.log"])).is_some());
        assert!(interactive_reason("tail", &v(&["-n", "20", "a.log"])).is_none());
        assert!(interactive_reason("tail", &v(&["-nf", "a.log"])).is_some());
        assert!(interactive_reason("tail", &v(&["-100f", "a.log"])).is_some());
        assert!(interactive_reason("tail", &v(&["--follow=name", "a.log"])).is_some());
    }

    #[test]
    fn normal_commands_pass_interactive_check() {
        assert!(interactive_reason("git", &v(&["status"])).is_none());
        assert!(interactive_reason("echo hello", &[]).is_none());
        // 整行命令同样按首段判定
        assert!(interactive_reason("tail -f x.log", &[]).is_some());
    }

    #[test]
    fn clamp_timeout_bounds_values() {
        assert_eq!(clamp_timeout(None), None);
        assert_eq!(
            clamp_timeout(Some(0)),
            Some(Duration::from_secs(MIN_TIMEOUT_SECS))
        );
        assert_eq!(clamp_timeout(Some(60)), Some(Duration::from_secs(60)));
        assert_eq!(
            clamp_timeout(Some(10_000)),
            Some(Duration::from_secs(MAX_TIMEOUT_SECS))
        );
    }
}
