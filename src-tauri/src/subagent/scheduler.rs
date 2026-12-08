//! 前台/后台子代理调度；后台 JoinSet 由独立 Tokio 任务拥有并持续驱动。

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use super::receipt::Receipt;
use super::{AgentSpawn, AgentStatus, AgentTask, Isolation, Role, SubagentContext};
use super::{manager, runner, worktree};

pub(super) const READ_LIMIT: usize = 4;
pub(super) const WRITE_LIMIT: usize = 1;
static READ_SEM: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(READ_LIMIT));
static WRITE_SEM: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(WRITE_LIMIT));

/// 同一失败签名允许的最大连续派发次数(含首次);超过即停止重派并上报。
const MAX_SAME_FAILURE: u32 = 2;
/// 失败计数表容量上限:根会话数 / 单个根下的签名数。只是启发式收敛,超出后清空重来,
/// 避免长期运行的应用里这张静态表无上限增长(每条签名含最多 160 字符任务描述)。
const MAX_ROOTS: usize = 128;
const MAX_KEYS_PER_ROOT: usize = 64;

/// root_id → (任务签名 → 连续失败次数)。
///
/// 主模型拿到失败回执后常原样重派同一个子任务(实测连续 4 次),
/// 这里按「角色+标题+任务描述」收敛:同因失败 2 次后直接拒绝,并给出工作区根与 scope。
static FAILURES: LazyLock<Mutex<HashMap<String, HashMap<String, u32>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn signature(spec: &AgentSpawn) -> String {
    let task: String = spec.task.trim().to_lowercase().chars().take(160).collect();
    format!(
        "{}|{}|{}",
        spec.role.as_str(),
        spec.title.trim().to_lowercase(),
        task
    )
}

fn failure_count(root_id: &str, spec: &AgentSpawn) -> u32 {
    let Ok(map) = FAILURES.lock() else {
        return 0;
    };
    map.get(root_id)
        .and_then(|m| m.get(&signature(spec)))
        .copied()
        .unwrap_or(0)
}

fn record_outcome(ctx: &SubagentContext, spec: &AgentSpawn, status: AgentStatus) {
    let Ok(mut map) = FAILURES.lock() else {
        return;
    };
    let key = signature(spec);
    let root = ctx.root_id.clone();
    if !matches!(status, AgentStatus::Failed | AgentStatus::Partial) {
        if let Some(entry) = map.get_mut(&root) {
            entry.remove(&key);
            if entry.is_empty() {
                map.remove(&root);
            }
        }
        return;
    }
    // 容量兜底:优先保证不无限增长,极端情况下丢弃历史计数(最多退化为多试一次)。
    if !map.contains_key(&root) && map.len() >= MAX_ROOTS {
        map.clear();
    }
    let entry = map.entry(root).or_default();
    if entry.len() >= MAX_KEYS_PER_ROOT {
        entry.clear();
    }
    *entry.entry(key).or_insert(0) += 1;
}

pub(super) async fn spawn(ctx: &SubagentContext, specs: Vec<AgentSpawn>) -> Vec<AgentTask> {
    let mut background = Vec::new();
    let mut foreground = Vec::new();
    for (index, spec) in specs.into_iter().enumerate() {
        if spec.background {
            background.push((index, spec));
        } else {
            foreground.push((index, spec));
        }
    }
    let mut indexed = start_group(ctx, background, true).await;
    indexed.extend(start_group(ctx, foreground, false).await);
    indexed.sort_by_key(|(index, _)| *index);
    indexed.into_iter().map(|(_, task)| task).collect()
}

async fn start_group(
    ctx: &SubagentContext,
    indexed: Vec<(usize, AgentSpawn)>,
    background: bool,
) -> Vec<(usize, AgentTask)> {
    if indexed.is_empty() {
        return Vec::new();
    }
    // 先做同因收敛:同一签名已失败 MAX_SAME_FAILURE 次的子任务不再原样重派。
    let mut out: Vec<(usize, AgentTask)> = Vec::new();
    let mut runnable: Vec<(usize, AgentSpawn)> = Vec::new();
    for (index, spec) in indexed {
        let count = failure_count(&ctx.root_id, &spec);
        if count >= MAX_SAME_FAILURE {
            let workspace = crate::fs::paths::resolve_workspace_root(ctx.session_id.as_deref())
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "(未知)".into());
            let scope = if spec.scope.is_empty() {
                "未声明(Worker 必须有写 scope)".to_string()
            } else {
                spec.scope.join(", ")
            };
            let reason = format!(
                "同一子任务已连续失败 {count} 次,已停止重派(签名:{});工作区根:{workspace};允许 scope:{scope};\
                 请先读回执修正路径/scope,或由主代理直接处理,禁止原样重派。",
                signature(&spec)
            );
            let mut rejected = manager::reject(ctx, std::slice::from_ref(&spec), &reason);
            if let Some(task) = rejected.pop() {
                out.push((index, task));
            }
            continue;
        }
        runnable.push((index, spec));
    }
    if runnable.is_empty() {
        return out;
    }
    let (indexes, specs): (Vec<_>, Vec<_>) = runnable.into_iter().unzip();
    let tasks = match manager::prepare(ctx, &specs) {
        Ok(tasks) => tasks,
        Err(reason) => {
            out.extend(
                manager::reject(ctx, &specs, &reason)
                    .into_iter()
                    .zip(indexes)
                    .map(|(task, index)| (index, task)),
            );
            out.sort_by_key(|(index, _)| *index);
            return out;
        }
    };
    for task in &tasks {
        manager::emit(ctx, task);
    }
    let ids: Vec<String> = tasks.iter().map(|task| task.id.clone()).collect();
    let snapshots = tasks.clone();
    let mut tree_ctx = ctx.clone();
    tree_ctx.deadline = manager::root_deadline(&ctx.root_id).unwrap_or(ctx.deadline);
    let mut set = JoinSet::new();
    for (task, spec) in tasks.into_iter().zip(specs) {
        let task_ctx = tree_ctx.clone();
        set.spawn(async move { execute(task_ctx, task, spec).await });
    }
    if background {
        // 不保存 JoinHandle 也不会 abort:Tokio 的 detach 语义保证任务继续运行。
        tokio::spawn(drive(set, tree_ctx, ids));
        out.extend(snapshots.into_iter().zip(indexes).map(|(t, i)| (i, t)));
        out.sort_by_key(|(index, _)| *index);
        return out;
    }
    drive(set, tree_ctx, ids.clone()).await;
    let current = manager::status(&ctx.root_id);
    out.extend(
        ids.into_iter()
            .filter_map(|id| current.iter().find(|task| task.id == id).cloned())
            .zip(indexes)
            .map(|(task, index)| (index, task)),
    );
    out.sort_by_key(|(index, _)| *index);
    out
}

async fn drive(mut set: JoinSet<()>, ctx: SubagentContext, ids: Vec<String>) {
    let mut join_failed = false;
    while let Some(result) = set.join_next().await {
        join_failed |= result.is_err();
    }
    if !join_failed {
        return;
    }
    for task in manager::status(&ctx.root_id)
        .into_iter()
        .filter(|task| ids.contains(&task.id) && !task.status.is_terminal())
    {
        let mut receipt = Receipt::failure("子代理任务异常退出。", Vec::new());
        worktree::finish(&task.id, AgentStatus::Failed, &mut receipt);
        manager::update(
            &ctx,
            &task.id,
            AgentStatus::Failed,
            Some("子代理异常退出"),
            Some(receipt),
        );
    }
}

async fn execute(ctx: SubagentContext, task: AgentTask, spec: AgentSpawn) {
    let id = task.id.clone();
    let root_cancel = manager::root_cancel(&ctx.root_id);
    let parent_cancel = ctx.sink.cancel_flag();
    manager::update(&ctx, &id, AgentStatus::Waiting, Some("等待并发槽位"), None);
    let semaphore = if task.role == Role::Worker {
        &*WRITE_SEM
    } else {
        &*READ_SEM
    };
    let delay = ctx.deadline.saturating_duration_since(Instant::now());
    let _permit = tokio::select! {
        permit = semaphore.acquire() => permit.expect("全局子代理信号量不会关闭"),
        _ = root_cancel.cancelled() => {
            manager::update(&ctx, &id, AgentStatus::Cancelled, Some("任务树已取消"), Some(Receipt::failure("任务树已取消。", Vec::new())));
            return;
        }
        _ = parent_cancel.cancelled() => {
            manager::update(&ctx, &id, AgentStatus::Cancelled, Some("父任务已取消"), Some(Receipt::failure("父任务已取消。", Vec::new())));
            return;
        }
        _ = tokio::time::sleep(delay) => {
            manager::update(&ctx, &id, AgentStatus::Partial, Some("等待槽位时到达 deadline"), Some(Receipt::partial("任务树已超过整树 deadline。", Vec::new())));
            return;
        }
    };
    manager::update(&ctx, &id, AgentStatus::Running, Some("启动子代理"), None);
    let tree = if spec.isolation == Some(Isolation::Worktree) {
        match worktree::create(&ctx, &task).await {
            Ok(tree) => Some(tree),
            Err(reason) => {
                manager::update(
                    &ctx,
                    &id,
                    AgentStatus::Failed,
                    Some("worktree 创建失败"),
                    Some(Receipt::failure(&reason, Vec::new())),
                );
                return;
            }
        }
    } else {
        None
    };
    let mut outcome = runner::run(&ctx, &task, &spec, tree.as_ref()).await;
    if outcome.retryable && task.role.is_readonly() && outcome.status == AgentStatus::Failed {
        manager::update(
            &ctx,
            &id,
            AgentStatus::Waiting,
            Some("只读任务失败，重试一次"),
            None,
        );
        outcome = runner::run(&ctx, &task, &spec, tree.as_ref()).await;
    }
    if tree.is_some() {
        worktree::finish(&id, outcome.status, &mut outcome.receipt);
    }
    let final_status = outcome.status;
    manager::update(
        &ctx,
        &id,
        outcome.status,
        outcome.action.as_deref(),
        Some(outcome.receipt),
    );
    // 同因失败收敛:失败/部分完成累计,成功则清零。
    record_outcome(&ctx, &spec, final_status);
}
