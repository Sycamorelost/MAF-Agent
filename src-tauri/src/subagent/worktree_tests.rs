use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::json;

use super::AgentStatus;
use super::receipt::{Receipt, ReceiptStatus};
use super::worktree::{action, create_at};
use crate::provider::{ToolCall, ToolCallFunction};

fn git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .expect("测试需要 git 可执行文件");
    assert!(
        output.status.success(),
        "git {args:?} 失败:{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn repo() -> PathBuf {
    let root = std::env::temp_dir().join(format!("maf-worktree-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    git(&root, &["init"]);
    git(
        &root,
        &["config", "user.email", "agent-test@example.invalid"],
    );
    git(&root, &["config", "user.name", "Agent Test"]);
    std::fs::write(root.join("base.txt"), "base").unwrap();
    git(&root, &["add", "base.txt"]);
    git(&root, &["commit", "-m", "base"]);
    root
}

fn write_call(path: &str) -> ToolCall {
    ToolCall {
        id: "write".into(),
        r#type: "function".into(),
        function: ToolCallFunction {
            name: "fs_write".into(),
            arguments: json!({"path":path,"content":"isolated"}).to_string(),
        },
    }
}

fn shell_call() -> ToolCall {
    ToolCall {
        id: "shell".into(),
        r#type: "function".into(),
        function: ToolCallFunction {
            name: "shell_exec".into(),
            arguments: json!({"command":"echo","cwd":"."}).to_string(),
        },
    }
}

fn parsed_path(call: &ToolCall, key: &str) -> PathBuf {
    let args: serde_json::Value = serde_json::from_str(&call.function.arguments).unwrap();
    PathBuf::from(args[key].as_str().unwrap())
}

#[test]
fn isolated_relative_writes_do_not_pollute_main_and_merge_explicitly() {
    let main = repo();
    let root_id = format!("root-{}", uuid::Uuid::new_v4());
    let task_id = format!("agent-merge-{}", uuid::Uuid::new_v4());
    let tree = create_at(&main, &root_id, &task_id).unwrap();
    let (mut calls, scopes) = tree
        .prepare_calls(vec![write_call("src/new.txt"), shell_call()], &[".".into()])
        .unwrap();
    let target = parsed_path(&calls.remove(0), "path");
    let cwd = parsed_path(&calls.remove(0), "cwd");
    let raw_root = tree.path.to_string_lossy();
    let isolated_root = PathBuf::from(raw_root.strip_prefix(r"\\?\").unwrap_or(&raw_root));
    assert!(target.starts_with(&isolated_root) && cwd.starts_with(&isolated_root));
    assert_eq!(scopes.len(), 1);
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, "isolated").unwrap();
    assert!(!main.join("src/new.txt").exists());
    assert!(
        tree.prepare_calls(vec![write_call("../escape.txt")], &[".".into()])
            .is_err()
    );

    let mut receipt = Receipt::partial("done", Vec::new());
    receipt.status = ReceiptStatus::Completed;
    super::worktree::finish(&tree.task_id, AgentStatus::Completed, &mut receipt);
    let worktree = receipt.worktree.clone().unwrap();
    assert_eq!(worktree.changed_files, ["src/new.txt"]);
    assert_eq!(worktree.state, "ready");
    assert!(!worktree.branch.is_empty() && PathBuf::from(&worktree.path).is_dir());

    let merged = action(&root_id, &tree.task_id, "merge").unwrap();
    assert_eq!(merged["worktree"]["state"], "merged");
    assert_eq!(
        std::fs::read_to_string(main.join("src/new.txt")).unwrap(),
        "isolated"
    );
    assert!(!tree.path.exists());
    std::fs::remove_dir_all(main).ok();
}

#[test]
fn failed_work_is_preserved_for_query_and_discard_never_touches_main() {
    let main = repo();
    let root_id = format!("root-{}", uuid::Uuid::new_v4());
    let task_id = format!("agent-discard-{}", uuid::Uuid::new_v4());
    let tree = create_at(&main, &root_id, &task_id).unwrap();
    std::fs::write(tree.path.join("discard.txt"), "temporary").unwrap();
    let mut receipt = Receipt::failure("cancelled", Vec::new());
    super::worktree::finish(&tree.task_id, AgentStatus::Cancelled, &mut receipt);
    assert_eq!(receipt.worktree.as_ref().unwrap().state, "preserved");
    assert_eq!(receipt.files, ["discard.txt"]);
    assert!(tree.path.join("discard.txt").exists());
    assert!(!main.join("discard.txt").exists());

    let discarded = action(&root_id, &tree.task_id, "discard").unwrap();
    assert_eq!(discarded["worktree"]["state"], "discarded");
    assert!(!tree.path.exists());
    assert!(!main.join("discard.txt").exists());
    assert!(action("other-root", &tree.task_id, "merge").is_err());
    std::fs::remove_dir_all(main).ok();
}

#[test]
fn merge_conflict_keeps_isolated_directory_and_reports_error() {
    let main = repo();
    let root_id = format!("root-{}", uuid::Uuid::new_v4());
    let task_id = format!("agent-conflict-{}", uuid::Uuid::new_v4());
    let tree = create_at(&main, &root_id, &task_id).unwrap();
    std::fs::write(tree.path.join("base.txt"), "worker").unwrap();
    std::fs::write(main.join("base.txt"), "main").unwrap();
    git(&main, &["add", "base.txt"]);
    git(&main, &["commit", "-m", "conflicting main change"]);
    let mut receipt = Receipt::partial("done", Vec::new());
    receipt.status = ReceiptStatus::Completed;
    super::worktree::finish(&task_id, AgentStatus::Completed, &mut receipt);
    let error = action(&root_id, &task_id, "merge").unwrap_err();
    assert!(error.contains("worktree 与分支均已保留"), "实际:{error}");
    assert!(tree.path.join("base.txt").is_file());
    assert!(main.join("base.txt").is_file());
    assert!(
        main.join(".git/MERGE_HEAD").exists(),
        "不得自动清理冲突状态"
    );
    action(&root_id, &task_id, "discard").unwrap();
    assert!(main.join(".git/MERGE_HEAD").exists());
    std::fs::remove_dir_all(main).ok();
}

#[test]
fn non_git_workspace_is_rejected_without_fallback() {
    let plain = std::env::temp_dir().join(format!("maf-not-git-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&plain).unwrap();
    let task_id = format!("agent-no-git-{}", uuid::Uuid::new_v4());
    let error = create_at(&plain, "root", &task_id).unwrap_err();
    assert!(error.contains("不会回退写主工作区"));
    assert!(!plain.join("agent-no-git").exists());
    std::fs::remove_dir_all(plain).ok();
}
