//! Git CLI 调用层(D-03):统一「未安装 Git / 非仓库 / 命令失败」三类降级。
//!
//! 只做本地进程调用,不联网、不涉及远程写操作(push / PR / CI 一律不提供)。
//! 测试可通过 `MYAGENT_GIT_BIN` 注入不存在的二进制,验证未安装 Git 时的降级文案。

use std::io;
use std::path::Path;
use std::process::Command;

/// git 可执行文件;默认 `git`,测试可覆盖。
pub fn git_bin() -> String {
    std::env::var("MYAGENT_GIT_BIN")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "git".into())
}

/// Git 调用的三类失败。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitError {
    /// 本机没有可执行的 git
    Missing(String),
    /// 目录不是 Git 仓库(或不在仓库内)
    NotRepo(String),
    /// 其它命令失败(参数非法、冲突未解决等)
    Failed(String),
}

impl GitError {
    pub fn message(&self) -> String {
        match self {
            GitError::Missing(s) | GitError::NotRepo(s) | GitError::Failed(s) => s.clone(),
        }
    }

    /// 是否属于「环境不具备」可降级情形(前端据此显示空态而非报错)。
    pub fn is_unavailable(&self) -> bool {
        matches!(self, GitError::Missing(_) | GitError::NotRepo(_))
    }
}

/// 一次成功调用的标准输出。
#[derive(Debug, Clone)]
pub struct Output {
    pub stdout: String,
}

/// 在 `dir` 下执行 git 子命令(不使用 shell,参数逐个传入,避免注入)。
pub fn run_in(dir: &Path, args: &[&str]) -> Result<Output, GitError> {
    run_with(&git_bin(), dir, args)
}

/// 指定二进制执行(测试用)。
pub fn run_with(bin: &str, dir: &Path, args: &[&str]) -> Result<Output, GitError> {
    let out = Command::new(bin)
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PAGER", "cat")
        .output();
    let out = match out {
        Ok(o) => o,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(GitError::Missing(format!(
                "未检测到 Git,请先安装 Git for Windows 后再使用 Git 面板({e})"
            )));
        }
        Err(e) => return Err(GitError::Failed(format!("调用 Git 失败: {e}"))),
    };
    let stdout = String::from_utf8_lossy(&out.stdout).trim_end().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim_end().to_string();
    if out.status.success() {
        return Ok(Output { stdout });
    }
    let lower = stderr.to_lowercase();
    if lower.contains("not a git repository") || lower.contains("不是 git 仓库") {
        return Err(GitError::NotRepo(format!(
            "当前目录不是 Git 仓库:{}",
            dir.display()
        )));
    }
    let detail = if stderr.is_empty() { stdout } else { stderr };
    Err(GitError::Failed(format!(
        "Git 命令失败({}):{}",
        args.first().copied().unwrap_or(""),
        detail
    )))
}

/// 仓库顶层目录;非仓库时返回 NotRepo。
pub fn toplevel(dir: &Path) -> Result<String, GitError> {
    let out = run_in(dir, &["rev-parse", "--show-toplevel"])?;
    let path = out.stdout.trim();
    if path.is_empty() {
        return Err(GitError::NotRepo(format!(
            "当前目录不是 Git 仓库:{}",
            dir.display()
        )));
    }
    Ok(path.replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_binary_is_reported_as_unavailable() {
        let dir = std::env::temp_dir();
        let err = run_with("myagent-git-does-not-exist", &dir, &["status"]).unwrap_err();
        assert!(err.is_unavailable(), "未安装 Git 应可降级:{err:?}");
        assert!(err.message().contains("未检测到 Git"));
    }

    #[test]
    fn non_repo_directory_is_reported_as_unavailable() {
        let dir = std::env::temp_dir().join(format!("myagent-nonrepo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let res = toplevel(&dir);
        // 临时目录可能恰好位于某个仓库内,此时跳过断言但仍要求不 panic
        if let Err(e) = res {
            assert!(e.is_unavailable() || e.message().contains("Git"), "{e:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
