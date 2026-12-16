//! Git 写操作与只读查询(D-03)。全部通过本地 `git` CLI 执行,参数逐个传入。
//!
//! 刻意不提供:push / force / PR / CI / 自动合并 —— 与本项目「本地优先」边界一致。

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::run::{GitError, run_in};
use super::status::{RepoStatus, repo_status};

/// 提交记录。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommitEntry {
    pub hash: String,
    pub short: String,
    pub author: String,
    pub date: String,
    pub subject: String,
}

/// stash 条目。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StashEntry {
    pub index: u32,
    pub name: String,
    pub subject: String,
}

/// blame 一行。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlameLine {
    pub line: u32,
    pub short: String,
    pub author: String,
    pub content: String,
}

/// 冲突块。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConflictBlock {
    pub start_line: u32,
    pub end_line: u32,
    pub ours: String,
    pub theirs: String,
}

/// 校验仓库相对路径:拒绝绝对路径、`..` 与空串。
pub fn validate_rel_path(path: &str) -> Result<String, String> {
    let p = path.trim().replace('\\', "/");
    if p.is_empty() {
        return Err("路径不能为空".into());
    }
    if p.starts_with('/') || p.contains(':') {
        return Err(format!("只接受仓库内相对路径:{path}"));
    }
    if p.split('/').any(|seg| seg == "..") {
        return Err(format!("路径不允许跳出仓库:{path}"));
    }
    Ok(p)
}

/// 校验分支名:拒绝以 `-` 开头、控制字符与常见非法序列。
pub fn validate_branch(name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("分支名不能为空".into());
    }
    if n.len() > 100 {
        return Err("分支名过长".into());
    }
    if n.starts_with('-') || n == "HEAD" || n.contains("..") || n.contains(' ') {
        return Err(format!("非法分支名:{name}"));
    }
    if n.chars().any(|c| c.is_control()) {
        return Err("分支名包含控制字符".into());
    }
    Ok(n.to_string())
}

fn repo_root(dir: &Path) -> Result<std::path::PathBuf, String> {
    let status = repo_status(dir);
    if !status.is_repo {
        return Err(status
            .message
            .unwrap_or_else(|| "当前目录不是 Git 仓库".into()));
    }
    Ok(std::path::PathBuf::from(status.root))
}

/// 暂存指定文件。
pub fn stage(dir: &Path, paths: &[String]) -> Result<(), String> {
    let root = repo_root(dir)?;
    let mut args = vec!["add", "--"];
    let mut owned = Vec::new();
    for p in paths {
        owned.push(validate_rel_path(p)?);
    }
    if owned.is_empty() {
        return Ok(());
    }
    args.extend(owned.iter().map(String::as_str));
    run_in(&root, &args).map(|_| ()).map_err(|e| e.message())
}

/// 取消暂存(保留工作区内容)。
pub fn unstage(dir: &Path, paths: &[String]) -> Result<(), String> {
    let root = repo_root(dir)?;
    if paths.is_empty() {
        return Ok(());
    }
    let mut owned = Vec::new();
    for p in paths {
        owned.push(validate_rel_path(p)?);
    }
    let mut args = vec!["restore", "--staged", "--"];
    args.extend(owned.iter().map(String::as_str));
    match run_in(&root, &args) {
        // 尚无 HEAD 的仓库(首次提交前)restore --staged 不可用,退化为 reset
        Err(GitError::Failed(_)) => {
            let mut fallback = vec!["rm", "--cached", "-r", "--quiet", "--"];
            fallback.extend(owned.iter().map(String::as_str));
            run_in(&root, &fallback)
                .map(|_| ())
                .map_err(|e| e.message())
        }
        other => other.map(|_| ()).map_err(|e| e.message()),
    }
}

/// 提交暂存区;返回新提交。
pub fn commit(dir: &Path, message: &str) -> Result<CommitEntry, String> {
    let msg = message.trim();
    if msg.is_empty() {
        return Err("提交信息不能为空".into());
    }
    if msg.chars().count() > 2000 {
        return Err("提交信息过长(上限 2000 字)".into());
    }
    let root = repo_root(dir)?;
    run_in(&root, &["commit", "-m", msg]).map_err(|e| e.message())?;
    let head = run_in(
        &root,
        &[
            "log",
            "-1",
            "--pretty=%H%x1f%h%x1f%an%x1f%ad%x1f%s",
            "--date=iso-strict",
        ],
    )
    .map_err(|e| e.message())?;
    parse_commit_line(&head.stdout).ok_or_else(|| "提交成功但读取提交记录失败".to_string())
}

fn parse_commit_line(line: &str) -> Option<CommitEntry> {
    let mut it = line.split('\u{1f}');
    Some(CommitEntry {
        hash: it.next()?.to_string(),
        short: it.next()?.to_string(),
        author: it.next()?.to_string(),
        date: it.next()?.to_string(),
        subject: it.next().unwrap_or("").to_string(),
    })
}

/// 提交历史(新 → 旧)。
pub fn log(dir: &Path, limit: u32) -> Result<Vec<CommitEntry>, String> {
    let root = repo_root(dir)?;
    let limit = limit.clamp(1, 200).to_string();
    let out = run_in(
        &root,
        &[
            "log",
            &format!("-{limit}"),
            "--pretty=%H%x1f%h%x1f%an%x1f%ad%x1f%s",
            "--date=iso-strict",
        ],
    )
    .map_err(|e| e.message())?;
    Ok(out.stdout.lines().filter_map(parse_commit_line).collect())
}

/// 新建分支;`checkout` 为真时同时切换。
pub fn branch_create(dir: &Path, name: &str, checkout: bool) -> Result<(), String> {
    let n = validate_branch(name)?;
    let root = repo_root(dir)?;
    let args = if checkout {
        vec!["switch", "-c", n.as_str()]
    } else {
        vec!["branch", n.as_str()]
    };
    run_in(&root, &args).map(|_| ()).map_err(|e| e.message())
}

/// 切换分支。
pub fn checkout(dir: &Path, name: &str) -> Result<(), String> {
    let n = validate_branch(name)?;
    let root = repo_root(dir)?;
    run_in(&root, &["switch", &n])
        .map(|_| ())
        .map_err(|e| e.message())
}

/// stash 列表。
pub fn stash_list(dir: &Path) -> Result<Vec<StashEntry>, String> {
    let root = repo_root(dir)?;
    let out = run_in(&root, &["stash", "list", "--pretty=%gd%x1f%s"]).map_err(|e| e.message())?;
    let mut rows = Vec::new();
    for (i, line) in out.stdout.lines().enumerate() {
        let mut it = line.split('\u{1f}');
        let name = it.next().unwrap_or("").to_string();
        let subject = it.next().unwrap_or("").to_string();
        rows.push(StashEntry {
            index: i as u32,
            name,
            subject,
        });
    }
    Ok(rows)
}

/// 恢复 stash(可同时删除记录)。
pub fn stash_restore(dir: &Path, index: u32, drop: bool) -> Result<(), String> {
    let root = repo_root(dir)?;
    let name = format!("stash@{{{index}}}");
    run_in(&root, &["stash", "apply", &name]).map_err(|e| e.message())?;
    if drop {
        run_in(&root, &["stash", "drop", &name]).map_err(|e| e.message())?;
    }
    Ok(())
}

/// 文件 blame(最多 `max_lines` 行)。
pub fn blame(dir: &Path, path: &str, max_lines: u32) -> Result<Vec<BlameLine>, String> {
    let rel = validate_rel_path(path)?;
    let root = repo_root(dir)?;
    let n = max_lines.clamp(1, 2000);
    let out = run_in(
        &root,
        &[
            "blame",
            "--line-porcelain",
            "-L",
            &format!("1,{n}"),
            "--",
            &rel,
        ],
    )
    .map_err(|e| e.message())?;
    Ok(parse_blame(&out.stdout))
}

fn parse_blame(raw: &str) -> Vec<BlameLine> {
    let mut rows = Vec::new();
    let mut short = String::new();
    let mut author = String::new();
    let mut line_no = 0u32;
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("author ") {
            author = rest.to_string();
            continue;
        }
        if let Some(rest) = line.strip_prefix('\t') {
            rows.push(BlameLine {
                line: line_no,
                short: short.clone(),
                author: author.clone(),
                content: rest.to_string(),
            });
            continue;
        }
        // "<sha> <orig> <final> [<count>]"
        let mut it = line.split(' ');
        let Some(sha) = it.next() else { continue };
        if sha.len() < 7 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let _ = it.next();
        line_no = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        short = sha.chars().take(7).collect();
    }
    rows
}

/// 冲突块(`<<<<<<<` … `>>>>>>>`)。
pub fn conflicts(dir: &Path, path: &str) -> Result<Vec<ConflictBlock>, String> {
    let rel = validate_rel_path(path)?;
    let root = repo_root(dir)?;
    let text = std::fs::read_to_string(root.join(&rel))
        .map_err(|e| format!("读取冲突文件失败({rel}): {e}"))?;
    Ok(parse_conflicts(&text))
}

fn parse_conflicts(text: &str) -> Vec<ConflictBlock> {
    let mut out = Vec::new();
    let mut start = 0u32;
    let mut ours: Vec<&str> = Vec::new();
    let mut theirs: Vec<&str> = Vec::new();
    let mut state = 0u8; // 0=空闲 1=ours 2=theirs
    for (i, line) in text.lines().enumerate() {
        let no = i as u32 + 1;
        if line.starts_with("<<<<<<<") {
            state = 1;
            start = no;
            ours.clear();
            theirs.clear();
            continue;
        }
        if line.starts_with("=======") && state == 1 {
            state = 2;
            continue;
        }
        if line.starts_with(">>>>>>>") && state == 2 {
            out.push(ConflictBlock {
                start_line: start,
                end_line: no,
                ours: ours.join("\n"),
                theirs: theirs.join("\n"),
            });
            state = 0;
            continue;
        }
        if state == 1 {
            ours.push(line);
        } else if state == 2 {
            theirs.push(line);
        }
    }
    out
}

/// 依据暂存区状态生成提交信息(纯本地规则,不调用模型)。
pub fn suggest_commit_message(status: &RepoStatus) -> String {
    let files: Vec<&str> = status.staged.iter().map(|f| f.path.as_str()).collect();
    if files.is_empty() {
        return "chore: 无暂存改动".into();
    }
    let has_test = files
        .iter()
        .any(|p| p.contains("test") || p.contains("spec"));
    let has_doc = files
        .iter()
        .all(|p| p.ends_with(".md") || p.ends_with(".txt") || p.starts_with("docs/"));
    let kind = if has_doc {
        "docs"
    } else if has_test {
        "test"
    } else {
        "feat"
    };
    let listing = files.iter().take(4).cloned().collect::<Vec<_>>().join("、");
    let more = if files.len() > 4 {
        format!(" 等 {} 个文件", files.len())
    } else {
        String::new()
    };
    format!("{kind}: 更新 {listing}{more}")
}

#[cfg(test)]
mod tests {
    use super::{parse_conflicts, validate_branch, validate_rel_path};

    #[test]
    fn rejects_paths_outside_repo() {
        assert!(validate_rel_path("../etc/passwd").is_err());
        assert!(validate_rel_path("C:/x").is_err());
        assert!(validate_rel_path("  ").is_err());
        assert_eq!(validate_rel_path("src\\a.rs").unwrap(), "src/a.rs");
    }

    #[test]
    fn rejects_illegal_branch_names() {
        assert!(validate_branch("-x").is_err());
        assert!(validate_branch("a b").is_err());
        assert!(validate_branch("a..b").is_err());
        assert_eq!(validate_branch("feature/x").unwrap(), "feature/x");
    }

    #[test]
    fn extracts_conflict_blocks() {
        let text = "a\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> other\nb\n";
        let blocks = parse_conflicts(text);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].start_line, 2);
        assert_eq!(blocks[0].end_line, 6);
        assert_eq!(blocks[0].ours, "ours");
        assert_eq!(blocks[0].theirs, "theirs");
    }
}
