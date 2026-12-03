//! shell 探测与路径解析的唯一实现(PowerShell / cmd / Git Bash / WSL)。
//!
//! 候选顺序决定前端默认选项,可用性与绝对路径解析都只在这里跑 `where`;
//! 命令层(terminal_create / terminal_list_shells)只消费结果,不再重复探测。
//!
//! WSL:`wsl.exe` 存在不代表装了发行版。无发行版时不返回该入口,
//! 避免用户点开一个必然失败的终端。

use std::process::Command;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 构建一个在 Windows 上不弹控制台窗口的 `Command`。
///
/// 主程序是 `windows` 子系统(无控制台),Windows 规定 GUI 进程 spawn
/// 控制台程序(where / wsl 等)时会为子进程新建控制台窗口 → 一闪而过。
/// 探测命令只取输出、不需要窗口,统一加 `CREATE_NO_WINDOW` 抑制。
/// 其它平台是空操作,保持签名一致。
fn probe_command(program: &str) -> Command {
    let mut c = Command::new(program);
    #[cfg(windows)]
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellKind {
    /// PowerShell 7+(pwsh.exe),优先于 Windows PowerShell 5.1
    Pwsh,
    PowerShell,
    Cmd,
    /// Git for Windows 自带 bash
    GitBash,
    /// WSL 默认发行版
    Wsl,
    Custom,
}

/// 探测候选(按优先级排列,不做存在性判断)。
#[derive(Debug, Clone, Copy)]
pub struct ShellCandidate {
    pub kind: ShellKind,
    pub path: &'static str,
}

/// 固定优先级的 shell 候选。顺序决定前端默认选中项,不能按字母序重排。
pub fn shell_candidates() -> Vec<ShellCandidate> {
    vec![
        ShellCandidate {
            kind: ShellKind::Pwsh,
            path: "pwsh.exe",
        },
        ShellCandidate {
            kind: ShellKind::PowerShell,
            path: "powershell.exe",
        },
        ShellCandidate {
            kind: ShellKind::Cmd,
            path: "cmd.exe",
        },
        ShellCandidate {
            kind: ShellKind::GitBash,
            path: r"C:\Program Files\Git\bin\bash.exe",
        },
        ShellCandidate {
            kind: ShellKind::GitBash,
            path: r"C:\Program Files (x86)\Git\bin\bash.exe",
        },
        ShellCandidate {
            kind: ShellKind::Wsl,
            path: "wsl.exe",
        },
    ]
}

/// 返回本机真实可用的 shell,保持候选优先级并去重。
pub fn detect_windows_shells() -> Vec<(ShellKind, String)> {
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<(ShellKind, String)> = Vec::new();
    for cand in shell_candidates() {
        if !shell_available(cand.path) {
            continue;
        }
        // 客户端存在但没有任何发行版:入口必然失败,不展示
        if cand.kind == ShellKind::Wsl && !wsl_has_distro() {
            continue;
        }
        let key = cand.path.to_lowercase();
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        out.push((cand.kind, cand.path.to_string()));
    }
    // Git 安装在非标准目录时,由 PATH 上的 bash.exe 兜底(只认路径含 git 的)
    if !out.iter().any(|(k, _)| *k == ShellKind::GitBash)
        && let Some(path) = find_git_bash()
    {
        let key = path.to_lowercase();
        if !seen.contains(&key) {
            let at = out
                .iter()
                .position(|(k, _)| *k == ShellKind::Wsl)
                .unwrap_or(out.len());
            out.insert(at, (ShellKind::GitBash, path));
        }
    }
    out
}

/// `where` 命中的第一个非空路径。
fn where_first(name: &str) -> Option<String> {
    let out = probe_command("where").arg(name).output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .map(|l| l.to_string())
}

/// 从 PATH 上找 Git 自带的 bash;找不到或不是 Git 目录则返回 None。
fn find_git_bash() -> Option<String> {
    let out = probe_command("where").arg("bash.exe").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .map(|l| l.trim())
        .find(|l| l.to_ascii_lowercase().contains("git"))
        .map(|l| l.to_string())
}

/// 路径是否可直接使用:带目录的候选按文件存在性判断,否则交给 `where`。
pub fn shell_available(path: &str) -> bool {
    if std::path::Path::new(path).is_file() {
        return true;
    }
    where_first(path.split(' ').next().unwrap_or(path)).is_some()
}

/// 把 PATH 上的名字解析成绝对路径;已带目录或查不到时原样返回(由 spawn 报错)。
pub fn resolve_shell_path(shell: &str) -> String {
    if std::path::Path::new(shell).is_file() {
        return shell.to_string();
    }
    let first = shell.split(' ').next().unwrap_or(shell);
    where_first(first).unwrap_or_else(|| shell.to_string())
}

/// WSL 是否至少安装了一个发行版。
///
/// `wsl.exe -l -q` 在无发行版时仍可能返回成功但输出为空;输出为 UTF-16LE,
/// 去掉 NUL 字节后仍有非空行才算有发行版。
pub fn wsl_has_distro() -> bool {
    let out = match probe_command("wsl.exe").arg("-l").arg("-q").output() {
        Ok(o) => o,
        Err(_) => return false,
    };
    if !out.status.success() {
        return false;
    }
    let text: String = String::from_utf8_lossy(&out.stdout)
        .chars()
        .filter(|c| *c != '\0')
        .collect();
    text.lines().any(|l| !l.trim().is_empty())
}
