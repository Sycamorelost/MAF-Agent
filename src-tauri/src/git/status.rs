//! Git 工作区状态(D-03):解析 `git status --porcelain=v2 --branch -z`。
//!
//! 只读;不做任何写入。分门别类给出「已暂存 / 未暂存 / 未跟踪 / 冲突」四组,
//! 与 VS Code 源码管理面板一致,便于前端按组渲染与批量操作。

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::run::{GitError, run_in};

/// 一个文件条目。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileEntry {
    /// 仓库相对路径(统一 `/`)
    pub path: String,
    /// 重命名前的路径
    pub orig_path: Option<String>,
    /// 暂存区状态码(`M`/`A`/`D`/`R`/`.`…)
    pub index_status: String,
    /// 工作区状态码
    pub worktree_status: String,
    /// 是否为冲突(合并未解决)
    pub conflict: bool,
}

/// 仓库状态快照。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoStatus {
    /// Git 可执行且目录是仓库
    pub available: bool,
    pub is_repo: bool,
    /// 仓库顶层目录
    pub root: String,
    pub branch: String,
    /// 分离头指针(不在任何分支上)
    pub detached: bool,
    pub ahead: u32,
    pub behind: u32,
    pub staged: Vec<FileEntry>,
    pub unstaged: Vec<FileEntry>,
    pub untracked: Vec<FileEntry>,
    pub conflicted: Vec<FileEntry>,
    /// 降级说明(未安装 Git / 非仓库时为 Some,前端显示空态)
    pub message: Option<String>,
}

impl RepoStatus {
    /// 不可用状态(未安装 Git 或非仓库),不视为错误。
    pub fn unavailable(root: &str, message: String) -> Self {
        Self {
            available: false,
            is_repo: false,
            root: root.to_string(),
            branch: String::new(),
            detached: false,
            ahead: 0,
            behind: 0,
            staged: Vec::new(),
            unstaged: Vec::new(),
            untracked: Vec::new(),
            conflicted: Vec::new(),
            message: Some(message),
        }
    }
}

/// porcelain v2 解析结果。
#[derive(Debug, Default)]
pub struct ParsedStatus {
    pub branch: String,
    pub detached: bool,
    pub ahead: u32,
    pub behind: u32,
    pub staged: Vec<FileEntry>,
    pub unstaged: Vec<FileEntry>,
    pub untracked: Vec<FileEntry>,
    pub conflicted: Vec<FileEntry>,
}

impl ParsedStatus {
    /// 组装成对外的状态快照。
    pub fn into_status(self, root: String) -> RepoStatus {
        RepoStatus {
            available: true,
            is_repo: true,
            root,
            branch: self.branch,
            detached: self.detached,
            ahead: self.ahead,
            behind: self.behind,
            staged: self.staged,
            unstaged: self.unstaged,
            untracked: self.untracked,
            conflicted: self.conflicted,
            message: None,
        }
    }
}

/// 解析 porcelain v2(`-z`)输出。纯函数,便于单测覆盖重命名/冲突/未跟踪。
pub fn parse_v2(raw: &str) -> ParsedStatus {
    let parts: Vec<&str> = raw.split('\0').collect();
    let mut out = ParsedStatus::default();
    let (mut branch, mut detached, mut ahead, mut behind) = (String::new(), false, 0u32, 0u32);
    let mut staged = Vec::new();
    let mut unstaged = Vec::new();
    let mut untracked = Vec::new();
    let mut conflicted = Vec::new();

    let mut i = 0;
    while i < parts.len() {
        let rec = parts[i];
        i += 1;
        if rec.is_empty() {
            continue;
        }
        if let Some(head) = rec.strip_prefix("# branch.head ") {
            if head == "(detached)" {
                detached = true;
            } else {
                branch = head.to_string();
            }
            continue;
        }
        if let Some(ab) = rec.strip_prefix("# branch.ab ") {
            let mut it = ab.split(' ');
            if let Some(a) = it.next().and_then(|v| v.strip_prefix('+')) {
                ahead = a.parse().unwrap_or(0);
            }
            if let Some(b) = it.next().and_then(|v| v.strip_prefix('-')) {
                behind = b.parse().unwrap_or(0);
            }
            continue;
        }
        if rec.starts_with('#') {
            continue;
        }
        if let Some(path) = rec.strip_prefix("? ") {
            untracked.push(FileEntry {
                path: path.to_string(),
                orig_path: None,
                index_status: "?".into(),
                worktree_status: "?".into(),
                conflict: false,
            });
            continue;
        }
        if rec.starts_with("! ") {
            continue;
        }
        if rec.starts_with("u ") {
            // u <XY> <sub> <m1> <m2> <m3> <mW> <h1> <h2> <h3> <path>
            let Some(path) = rec.splitn(11, ' ').nth(10) else {
                continue;
            };
            let xy = rec.split(' ').nth(1).unwrap_or("UU");
            conflicted.push(FileEntry {
                path: path.to_string(),
                orig_path: None,
                index_status: xy.chars().next().unwrap_or('U').to_string(),
                worktree_status: xy.chars().nth(1).unwrap_or('U').to_string(),
                conflict: true,
            });
            continue;
        }
        if rec.starts_with("2 ") {
            // 2 <XY> ... <Xscore> <path>\0<origPath>
            let Some(path) = rec.splitn(10, ' ').nth(9) else {
                continue;
            };
            let orig = parts
                .get(i)
                .map(|s| s.to_string())
                .filter(|s| !s.is_empty());
            if orig.is_some() {
                i += 1;
            }
            let xy = rec.split(' ').nth(1).unwrap_or("..");
            let entry = FileEntry {
                path: path.to_string(),
                orig_path: orig,
                index_status: xy.chars().next().unwrap_or('.').to_string(),
                worktree_status: xy.chars().nth(1).unwrap_or('.').to_string(),
                conflict: false,
            };
            push_split(entry, &mut staged, &mut unstaged);
            continue;
        }
        if rec.starts_with("1 ") {
            let Some(path) = rec.splitn(9, ' ').nth(8) else {
                continue;
            };
            let xy = rec.split(' ').nth(1).unwrap_or("..");
            let entry = FileEntry {
                path: path.to_string(),
                orig_path: None,
                index_status: xy.chars().next().unwrap_or('.').to_string(),
                worktree_status: xy.chars().nth(1).unwrap_or('.').to_string(),
                conflict: false,
            };
            push_split(entry, &mut staged, &mut unstaged);
        }
    }

    out.branch = branch;
    out.detached = detached;
    out.ahead = ahead;
    out.behind = behind;
    out.staged = staged;
    out.unstaged = unstaged;
    out.untracked = untracked;
    out.conflicted = conflicted;
    out
}

/// 按 X/Y 两位状态码分流:`.` 表示该侧无改动。
fn push_split(entry: FileEntry, staged: &mut Vec<FileEntry>, unstaged: &mut Vec<FileEntry>) {
    if entry.index_status != "." && entry.index_status != " " {
        staged.push(entry.clone());
    }
    if entry.worktree_status != "." && entry.worktree_status != " " {
        unstaged.push(entry);
    }
}

/// 读取仓库状态;未安装 Git 或非仓库时返回可降级的空状态。
pub fn repo_status(dir: &Path) -> RepoStatus {
    match repo_status_strict(dir) {
        Ok(s) => s,
        Err(e) if e.is_unavailable() => {
            RepoStatus::unavailable(&dir.display().to_string(), e.message())
        }
        Err(e) => RepoStatus {
            message: Some(e.message()),
            ..RepoStatus::unavailable(&dir.display().to_string(), e.message())
        },
    }
}

fn repo_status_strict(dir: &Path) -> Result<RepoStatus, GitError> {
    let root = super::run::toplevel(dir)?;
    let out = run_in(
        Path::new(&root),
        &[
            "status",
            "--porcelain=v2",
            "--branch",
            "-z",
            "--untracked-files=all",
        ],
    )?;
    let parsed = parse_v2(&out.stdout);
    Ok(parsed.into_status(root))
}

#[cfg(test)]
mod tests {
    use super::parse_v2;

    #[test]
    fn parses_branch_and_split_entries() {
        let raw = "# branch.oid abc\0# branch.head main\0# branch.ab +2 -1\0\
                   1 M. N... 100644 100644 100644 aaa bbb src/staged.rs\0\
                   1 .M N... 100644 100644 100644 aaa bbb src/dirty.rs\0\
                   ? notes/new.md\0";
        let p = parse_v2(raw);
        assert_eq!(p.branch, "main");
        assert!(!p.detached);
        assert_eq!((p.ahead, p.behind), (2, 1));
        assert_eq!(p.staged.len(), 1);
        assert_eq!(p.staged[0].path, "src/staged.rs");
        assert_eq!(p.unstaged.len(), 1);
        assert_eq!(p.unstaged[0].path, "src/dirty.rs");
        assert_eq!(p.untracked.len(), 1);
        assert_eq!(p.untracked[0].path, "notes/new.md");
        assert!(p.conflicted.is_empty());
    }

    #[test]
    fn parses_rename_and_conflict() {
        let raw = "# branch.head feature\0\
                   2 R. N... 100644 100644 100644 aaa bbb R100 src/new.rs\0src/old.rs\0\
                   u UU N... 100644 100644 100644 100644 aaa bbb ccc src/both.rs\0";
        let p = parse_v2(raw);
        assert_eq!(p.branch, "feature");
        assert_eq!(p.staged.len(), 1);
        assert_eq!(p.staged[0].path, "src/new.rs");
        assert_eq!(p.staged[0].orig_path.as_deref(), Some("src/old.rs"));
        assert!(p.unstaged.is_empty());
        assert_eq!(p.conflicted.len(), 1);
        assert_eq!(p.conflicted[0].path, "src/both.rs");
        assert!(p.conflicted[0].conflict);
    }

    #[test]
    fn detached_head_is_flagged() {
        let raw = "# branch.head (detached)\0";
        let p = parse_v2(raw);
        assert!(p.branch.is_empty());
        assert!(p.detached);
    }
}
