//! 前台/后台子代理调度；后台 JoinSet 由独立 Tokio 任务拥有并持续驱动。

use std::sync::LazyLock;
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
    let (indexes, specs): (Vec<_>, Vec<_>) = indexed.into_iter().unzip();
    let tasks = match manager::prepare(ctx, &specs) {
        Ok(tasks) => tasks,
        Err(reason) => {
            return manager::reject(ctx, &specs, &reason)
                .into_iter()
                .zip(indexes)
                .map(|(task, index)| (index, task))
                .collect();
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
        // 不保存 JoinHandle 也不会 abort：Tokio 的 detach 语义保证任务继续运行。
        tokio::spawn(drive(set, tree_ctx, ids));
        return snapshots
            .into_iter()
            .zip(indexes)
            .map(|(t, i)| (i, t))
            .collect();
    }
    drive(set, tree_ctx, ids.clone()).await;
    let current = manager::status(&ctx.root_id);
    ids.into_iter()
        .filter_map(|id| current.iter().find(|task| task.id == id).cloned())
        .zip(indexes)
        .map(|(task, index)| (index, task))
        .collect()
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
    manager::update(
        &ctx,
        &id,
        outcome.status,
        outcome.action.as_deref(),
        Some(outcome.receipt),
    );
}
