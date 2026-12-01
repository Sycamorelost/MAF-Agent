//! Worker git worktree 隔离、路径重写与显式 merge/discard 生命周期。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{LazyLock, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::receipt::Receipt;
use super::{AgentStatus, AgentTask, SubagentContext};
use crate::provider::ToolCall;

#[derive(Debug, Clone)]
pub(crate) struct Worktree {
    #[allow(dead_code)]
    pub task_id: String,
    pub path: PathBuf,
    workspace: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorktreeReceipt {
    pub path: String,
    pub branch: String,
    pub changed_files: Vec<String>,
    /// active/ready/preserved/conflict/merged/discarded。
    pub state: String,
}

#[derive(Clone)]
struct Record {
    root_id: String,
    task_id: String,
    git_root: PathBuf,
    path: PathBuf,
    branch: String,
    base: String,
    state: String,
    changed_files: Vec<String>,
}

static WORKTREES: LazyLock<Mutex<HashMap<String, Record>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn lock() -> MutexGuard<'static, HashMap<String, Record>> {
    WORKTREES.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) async fn create(ctx: &SubagentContext, task: &AgentTask) -> Result<Worktree, String> {
    let workspace = crate::fs::paths::resolve_workspace_root(ctx.session_id.as_deref())?;
    let root_id = ctx.root_id.clone();
    let task_id = task.id.clone();
    tokio::task::spawn_blocking(move || create_at(&workspace, &root_id, &task_id))
        .await
        .map_err(|e| format!("创建 worktree 线程异常:{e}"))?
}

pub(super) fn create_at(
    workspace: &Path,
    root_id: &str,
    task_id: &str,
) -> Result<Worktree, String> {
    let workspace = workspace
        .canonicalize()
        .map_err(|e| format!("工作区不可访问 `{}`:{e}", workspace.display()))?;
    let git_root = git_text(&workspace, &["rev-parse", "--show-toplevel"]).map_err(|e| {
        format!("isolation=worktree 需要可用 git 仓库，已拒绝且不会回退写主工作区：{e}")
    })?;
    let git_root = PathBuf::from(git_root);
    let base = git_text(&git_root, &["rev-parse", "--verify", "HEAD"])
        .map_err(|e| format!("git 仓库尚无可用 HEAD，无法创建 worktree：{e}"))?;
    let path = std::env::temp_dir().join("myagent-worktrees").join(task_id);
    let branch = format!("myagent/{task_id}");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建 worktree 父目录失败:{e}"))?;
    }
    let path_text = path.to_string_lossy().into_owned();
    git(
        &git_root,
        &["worktree", "add", "-b", &branch, &path_text, "HEAD"],
    )
    .map_err(|e| format!("创建 git worktree 失败，主工作区未用于写入：{e}"))?;
    let path = path.canonicalize().unwrap_or(path);
    let record = Record {
        root_id: root_id.into(),
        task_id: task_id.into(),
        git_root,
        path: path.clone(),
        branch,
        base,
        state: "active".into(),
        changed_files: Vec::new(),
    };
    lock().insert(task_id.into(), record);
    Ok(Worktree {
        task_id: task_id.into(),
        path,
        workspace,
    })
}

impl Worktree {
    /// 在执行前统一重写工具参数；绝对路径也不得越出 worktree。
    pub fn prepare_calls(
        &self,
        calls: Vec<ToolCall>,
        scopes: &[String],
    ) -> Result<(Vec<ToolCall>, Vec<String>), String> {
        let scopes = scopes
            .iter()
            .map(|scope| self.scope(scope))
            .collect::<Result<Vec<_>, _>>()?;
        let calls = calls
            .into_iter()
            .map(|mut call| {
                let raw = call.function.arguments.trim();
                if raw.is_empty() {
                    if matches!(call.function.name.as_str(), "shell_exec" | "test_run") {
                        call.function.arguments = json!({"cwd": self.path}).to_string();
                    }
                    return Ok(call);
                }
                let Ok(mut args) = serde_json::from_str::<Value>(raw) else {
                    return Ok(call); // 非法 JSON 由 dispatcher 拒绝，不会执行写入。
                };
                let Some(object) = args.as_object_mut() else {
                    return Ok(call);
                };
                let name = call.function.name.as_str();
                if matches!(name, "shell_exec" | "test_run") {
                    let cwd = object.get("cwd").and_then(Value::as_str).unwrap_or("");
                    object.insert("cwd".into(), self.path_arg(cwd)?.into());
                } else if object.contains_key("path") || matches!(name, "fs_list" | "fs_grep") {
                    let path = object.get("path").and_then(Value::as_str).unwrap_or("");
                    object.insert("path".into(), self.path_arg(path)?.into());
                }
                call.function.arguments = args.to_string();
                Ok(call)
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok((calls, scopes))
    }

    fn path_arg(&self, raw: &str) -> Result<String, String> {
        let path = Path::new(raw.trim());
        let target = if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.path.join(path)
        };
        Ok(display(
            &crate::fs::paths::ensure_within(&self.path, &target)
                .map_err(|e| format!("worktree 隔离路径 `{raw}` 越界，已阻止执行：{e}"))?,
        ))
    }

    fn scope(&self, raw: &str) -> Result<String, String> {
        let raw_path = Path::new(raw.trim());
        let relative = if raw_path.is_absolute() {
            raw_path
                .strip_prefix(&self.workspace)
                .map_err(|_| format!("Worker scope `{raw}` 不在原工作区内，无法映射到 worktree"))?
        } else {
            raw_path
        };
        self.path_arg(&relative.to_string_lossy())
    }
}

pub(super) fn finish(task_id: &str, status: AgentStatus, receipt: &mut Receipt) {
    let mut records = lock();
    let record = match records.get_mut(task_id) {
        Some(record) => record,
        None => return,
    };
    match changes(record) {
        Ok(files) => record.changed_files = files,
        Err(error) => receipt
            .issues
            .push(format!("读取 worktree 变更清单失败，目录已保留:{error}")),
    }
    record.state = if status == AgentStatus::Completed {
        "ready"
    } else {
        "preserved"
    }
    .into();
    receipt.files = record.changed_files.clone();
    receipt.worktree = Some(receipt_of(record));
}

pub(super) fn refresh_task(task: &mut AgentTask) {
    let Some(worktree) = task.receipt.as_mut().and_then(|r| r.worktree.as_mut()) else {
        return;
    };
    if let Some(record) = lock().get(&task.id) {
        *worktree = receipt_of(record);
    }
}

pub(crate) fn action(root_id: &str, task_id: &str, action: &str) -> Result<Value, String> {
    let record = lock()
        .get(task_id)
        .cloned()
        .ok_or_else(|| format!("不存在 worktree 子任务 `{task_id}`"))?;
    if record.root_id != root_id {
        return Err("不能操作其他任务树的 worktree".into());
    }
    if record.state == "active" {
        return Err("子代理仍在运行，完成后才能 merge/discard".into());
    }
    if matches!(record.state.as_str(), "merged" | "discarded") {
        return Err(format!("worktree 已处于 {} 状态", record.state));
    }
    match action {
        "merge" => merge(record),
        "discard" => discard(record),
        _ => Err("action 仅支持 merge 或 discard".into()),
    }
}

fn merge(mut record: Record) -> Result<Value, String> {
    let dirty = !status_changes(&record.path)?.is_empty();
    record.changed_files = changes(&record)?;
    if dirty {
        git(&record.path, &["add", "-A"])?;
        git(
            &record.path,
            &["commit", "-m", &format!("myagent: {}", record.task_id)],
        )
        .map_err(|e| format!("隔离变更提交失败，worktree 已保留：{e}"))?;
    }
    let branch = record.branch.clone();
    if let Err(error) = git(
        &record.git_root,
        &[
            "merge",
            "--no-ff",
            &branch,
            "-m",
            &format!("Merge {}", record.task_id),
        ],
    ) {
        let conflicted = record.git_root.join(".git").join("MERGE_HEAD").exists()
            || git_text(&record.git_root, &["rev-parse", "--git-path", "MERGE_HEAD"])
                .map(|p| {
                    let path = PathBuf::from(p);
                    let path = if path.is_absolute() {
                        path
                    } else {
                        record.git_root.join(path)
                    };
                    path.exists()
                })
                .unwrap_or(false);
        if conflicted {
            record.state = "conflict".into();
        }
        lock().insert(record.task_id.clone(), record.clone());
        return Err(format!(
            "git merge --no-ff 失败，worktree 与分支均已保留；不会自动强推或清理主仓库：{error}"
        ));
    }
    record.state = "merged".into();
    let warning = git(
        &record.git_root,
        &["worktree", "remove", &display(&record.path)],
    )
    .err()
    .map(|e| format!("已合并，但隔离目录清理失败，仍保留：{e}"));
    lock().insert(record.task_id.clone(), record.clone());
    Ok(snapshot(&record, warning))
}

fn discard(mut record: Record) -> Result<Value, String> {
    git(
        &record.git_root,
        &["worktree", "remove", "--force", &display(&record.path)],
    )
    .map_err(|e| format!("丢弃失败，worktree 原样保留：{e}"))?;
    record.state = "discarded".into();
    let warning = git(&record.git_root, &["branch", "-D", &record.branch])
        .err()
        .map(|e| format!("目录已丢弃，但隔离分支删除失败：{e}"));
    lock().insert(record.task_id.clone(), record.clone());
    Ok(snapshot(&record, warning))
}

fn receipt_of(record: &Record) -> WorktreeReceipt {
    WorktreeReceipt {
        path: display(&record.path),
        branch: record.branch.clone(),
        changed_files: record.changed_files.clone(),
        state: record.state.clone(),
    }
}

fn snapshot(record: &Record, warning: Option<String>) -> Value {
    let mut value = json!({
        "task_id": record.task_id,
        "root_id": record.root_id,
        "worktree": receipt_of(record),
        "main_root": display(&record.git_root),
    });
    if let Some(warning) = warning {
        value["warning"] = warning.into();
    }
    value
}

fn status_changes(path: &Path) -> Result<Vec<String>, String> {
    let output = git_text(path, &["status", "--porcelain", "--untracked-files=all"])?;
    Ok(output
        .lines()
        .filter_map(|line| line.get(3..))
        .map(|path| path.rsplit(" -> ").next().unwrap_or(path).trim().to_owned())
        .filter(|path| !path.is_empty())
        .collect())
}

fn changes(record: &Record) -> Result<Vec<String>, String> {
    let mut files = status_changes(&record.path)?;
    let committed = git_text(&record.path, &["diff", "--name-only", &record.base])?;
    files.extend(
        committed
            .lines()
            .map(str::trim)
            .filter(|path| !path.is_empty())
            .map(str::to_owned),
    );
    files.sort();
    files.dedup();
    Ok(files)
}

fn display(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned()
}

fn git_text(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|e| format!("无法启动 git:{e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn git(root: &Path, args: &[&str]) -> Result<(), String> {
    git_text(root, args).map(|_| ())
}
