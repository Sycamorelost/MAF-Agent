//! D-03 临时仓库集成测试:真实调用本机 git,覆盖 stage / commit / branch / 冲突 / 降级。

use std::path::{Path, PathBuf};
use std::process::Command;

fn git_ok(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git 执行失败");
    assert!(
        out.status.success(),
        "git {args:?} 失败:{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

struct TempRepo {
    dir: PathBuf,
}

impl TempRepo {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("myagent-git-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git_ok(&dir, &["init", "-q", "-b", "main"]);
        git_ok(&dir, &["config", "user.email", "dev@example.com"]);
        git_ok(&dir, &["config", "user.name", "Dev"]);
        git_ok(&dir, &["config", "commit.gpgsign", "false"]);
        Self { dir }
    }

    fn write(&self, rel: &str, text: &str) {
        let p = self.dir.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(p, text).unwrap();
    }

    fn commit_all(&self, msg: &str) {
        git_ok(&self.dir, &["add", "-A"]);
        git_ok(&self.dir, &["commit", "-q", "-m", msg]);
    }
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn stage_commit_and_log_roundtrip() {
    let repo = TempRepo::new("stage-commit");
    repo.write("src/a.txt", "one\n");

    let st = crate::git::repo_status(&repo.dir);
    assert!(st.is_repo, "刚 init 的仓库应被识别:{:?}", st.message);
    assert_eq!(st.branch, "main");
    assert_eq!(st.untracked.len(), 1);

    crate::git::stage(&repo.dir, &["src/a.txt".to_string()]).unwrap();
    let st = crate::git::repo_status(&repo.dir);
    assert_eq!(st.staged.len(), 1);
    assert_eq!(st.staged[0].path, "src/a.txt");

    let entry = crate::git::commit(&repo.dir, "feat: 新增 a.txt").unwrap();
    assert_eq!(entry.subject, "feat: 新增 a.txt");
    assert_eq!(entry.short.len(), 7);

    let logs = crate::git::log(&repo.dir, 10).unwrap();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].hash, entry.hash);

    // 提交后工作区干净
    let st = crate::git::repo_status(&repo.dir);
    assert!(st.staged.is_empty() && st.unstaged.is_empty() && st.untracked.is_empty());
}

#[test]
fn diff_reports_modification_and_binary() {
    let repo = TempRepo::new("diff");
    repo.write("a.txt", "one\ntwo\n");
    repo.write("logo.bin", "binary-ish");
    repo.commit_all("init");

    repo.write("a.txt", "one\nTWO\n");
    let d = crate::git::file_diff(&repo.dir, "a.txt", false).unwrap();
    assert_eq!(d.hunks.len(), 1);
    assert_eq!((d.additions, d.deletions), (1, 1));

    // 已暂存的差异在 --cached 下可见
    crate::git::stage(&repo.dir, &["a.txt".to_string()]).unwrap();
    let staged = crate::git::file_diff(&repo.dir, "a.txt", true).unwrap();
    assert_eq!(staged.hunks.len(), 1);
    let unstaged = crate::git::file_diff(&repo.dir, "a.txt", false).unwrap();
    assert!(unstaged.hunks.is_empty(), "暂存后工作区差异应为空");
}

#[test]
fn branch_create_and_checkout() {
    let repo = TempRepo::new("branch");
    repo.write("a.txt", "one\n");
    repo.commit_all("init");

    crate::git::branch_create(&repo.dir, "feature/x", true).unwrap();
    assert_eq!(crate::git::repo_status(&repo.dir).branch, "feature/x");

    crate::git::checkout(&repo.dir, "main").unwrap();
    assert_eq!(crate::git::repo_status(&repo.dir).branch, "main");

    assert!(crate::git::branch_create(&repo.dir, "-bad", true).is_err());
}

#[test]
fn merge_conflict_is_detected_and_parsed() {
    let repo = TempRepo::new("conflict");
    repo.write("a.txt", "base\n");
    repo.commit_all("base");

    git_ok(&repo.dir, &["switch", "-q", "-c", "other"]);
    repo.write("a.txt", "theirs\n");
    repo.commit_all("other");

    git_ok(&repo.dir, &["switch", "-q", "main"]);
    repo.write("a.txt", "ours\n");
    repo.commit_all("ours");

    let _ = Command::new("git")
        .arg("-C")
        .arg(&repo.dir)
        .args(["merge", "other"])
        .output()
        .unwrap();

    let st = crate::git::repo_status(&repo.dir);
    assert_eq!(st.conflicted.len(), 1, "合并失败应产生冲突条目");
    let blocks = crate::git::conflicts(&repo.dir, "a.txt").unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].ours, "ours");
    assert_eq!(blocks[0].theirs, "theirs");
}

#[test]
fn non_repo_and_escape_paths_degrade() {
    let dir = std::env::temp_dir().join(format!("myagent-notrepo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let st = crate::git::repo_status(&dir);
    assert!(!st.is_repo);
    assert!(st.message.is_some(), "非仓库需要给出可读说明");
    assert!(crate::git::stage(&dir, &["a.txt".to_string()]).is_err());
    let _ = std::fs::remove_dir_all(&dir);

    let repo = TempRepo::new("escape");
    repo.write("a.txt", "one\n");
    assert!(crate::git::stage(&repo.dir, &["../escape.txt".to_string()]).is_err());
}

#[test]
fn stash_list_and_restore() {
    let repo = TempRepo::new("stash");
    repo.write("a.txt", "one\n");
    repo.commit_all("init");
    repo.write("a.txt", "two\n");
    git_ok(&repo.dir, &["stash", "push", "-q", "-m", "wip"]);

    let rows = crate::git::stash_list(&repo.dir).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].index, 0);
    assert!(rows[0].subject.contains("wip"));

    assert!(crate::git::repo_status(&repo.dir).unstaged.is_empty());
    crate::git::stash_restore(&repo.dir, 0, false).unwrap();
    assert_eq!(crate::git::repo_status(&repo.dir).unstaged.len(), 1);
}

#[test]
fn blame_returns_lines_for_tracked_file() {
    let repo = TempRepo::new("blame");
    repo.write("a.txt", "one\ntwo\n");
    repo.commit_all("init");

    let rows = crate::git::blame(&repo.dir, "a.txt", 10).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].line, 1);
    assert_eq!(rows[0].author, "Dev");
    assert_eq!(rows[1].content, "two");
}

#[test]
fn suggests_message_from_staged_files() {
    use crate::git::status::{FileEntry, RepoStatus};

    let mut status = RepoStatus::unavailable(".", String::new());
    status.staged = vec![FileEntry {
        path: "src/lib/a.rs".into(),
        orig_path: None,
        index_status: "M".into(),
        worktree_status: ".".into(),
        conflict: false,
    }];
    assert!(crate::git::suggest_commit_message(&status).starts_with("feat: 更新 src/lib/a.rs"));
}
