//! 进程级任务树、整树预算与全局读写并发闸门。

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::Instant;

use uuid::Uuid;

use crate::cancel::CancelFlag;
use crate::provider::{StreamChunk, SubagentEvent};

use super::receipt::{Receipt, ReceiptStatus};
use super::{AgentSpawn, AgentStatus, AgentTask, Isolation, Role, SubagentContext};

pub(super) const MAX_DEPTH: u8 = 4;
pub(super) const MAX_TASKS_PER_ROOT: usize = 256;
/// 0 表示不限；与 `AppSettings.run_token_budget` 的 0 语义保持一致。
pub(super) const TOKEN_BUDGET: u64 = 0;

static TASKS: LazyLock<Mutex<HashMap<String, Vec<AgentTask>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static ROOTS: LazyLock<Mutex<HashMap<String, RootState>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

struct RootState {
    deadline: Instant,
    tokens: u64,
    cancel: CancelFlag,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

// TOKEN_BUDGET 是「0=不限」的占位常量(当前恒为 0),比较在该常量改为非 0 时才生效;
// 删除判定会直接改变预算语义,故保留条件并放行恒真/恒假的比较告警
#[allow(clippy::absurd_extreme_comparisons)]
pub(super) fn prepare(
    ctx: &SubagentContext,
    specs: &[AgentSpawn],
) -> Result<Vec<AgentTask>, String> {
    if !depth_allowed(ctx.depth) {
        return Err(format!("子代理深度超过上限 {MAX_DEPTH}，整批任务已拒绝。"));
    }
    let (root_cancel, root_tokens, root_deadline) = {
        let mut roots = lock(&ROOTS);
        let root = roots
            .entry(ctx.root_id.clone())
            .or_insert_with(|| RootState {
                deadline: ctx.deadline,
                tokens: 0,
                cancel: CancelFlag::new(),
            });
        root.deadline = root.deadline.min(ctx.deadline);
        (root.cancel.clone(), root.tokens, root.deadline)
    };
    if ctx.sink.is_cancelled() || root_cancel.is_cancelled() {
        return Err("任务树已取消。".into());
    }
    if Instant::now() >= root_deadline {
        root_cancel.cancel();
        return Err("任务树已超过整树 deadline。".into());
    }
    // TOKEN_BUDGET = 0 表示不限；非 0 时才在预检查拒绝。
    if TOKEN_BUDGET > 0 && root_tokens >= TOKEN_BUDGET {
        root_cancel.cancel();
        return Err(format!("任务树 token 预算已达 {TOKEN_BUDGET}。"));
    }
    let existing = lock(&TASKS).get(&ctx.root_id).map_or(0, Vec::len);
    if !within_task_budget(existing, specs.len()) {
        root_cancel.cancel();
        return Err(format!(
            "每棵任务树最多 {MAX_TASKS_PER_ROOT} 个任务；当前 {existing}，新增 {}，整树中止。",
            specs.len()
        ));
    }
    if let Some(spec) = specs
        .iter()
        .find(|s| s.role == Role::Worker && s.scope.iter().all(|p| p.trim().is_empty()))
    {
        return Err(format!("Worker `{}` 必须声明非空写 scope。", spec.title));
    }
    if let Some(spec) = specs
        .iter()
        .find(|s| s.isolation == Some(Isolation::Worktree) && s.role != Role::Worker)
    {
        return Err(format!(
            "isolation=worktree 仅 Worker 可用，`{}` 已拒绝。",
            spec.title
        ));
    }
    if let Some(conflict) = super::scope::conflict(&ctx.root_id, specs) {
        return Err(format!("Worker 写 scope 冲突：{conflict}"));
    }

    let depth = ctx.depth + 1;
    let tasks: Vec<AgentTask> = specs
        .iter()
        .map(|spec| new_task(ctx, spec, depth))
        .collect();
    lock(&TASKS)
        .entry(ctx.root_id.clone())
        .or_default()
        .extend(tasks.clone());
    Ok(tasks)
}

fn new_task(ctx: &SubagentContext, spec: &AgentSpawn, depth: u8) -> AgentTask {
    let id = format!("agent-{}", Uuid::new_v4());
    AgentTask {
        task_id: id.clone(),
        id,
        parent_id: Some(ctx.run_id.clone()),
        role: spec.role,
        agent: spec.agent.clone(),
        title: spec.title.clone(),
        status: AgentStatus::Queued,
        background: spec.background,
        isolation: spec.isolation,
        depth,
        scope: spec.scope.clone(),
        receipt: None,
        elapsed_ms: 0,
        current_action: Some("等待调度".into()),
        started: Instant::now(),
    }
}

pub(super) fn reject(ctx: &SubagentContext, specs: &[AgentSpawn], reason: &str) -> Vec<AgentTask> {
    let depth = ctx.depth.saturating_add(1);
    specs
        .iter()
        .map(|spec| {
            let mut task = new_task(ctx, spec, depth);
            task.status = AgentStatus::Failed;
            task.current_action = Some("任务已拒绝".into());
            task.receipt = Some(Receipt::failure(reason, Vec::new()));
            emit(ctx, &task);
            task
        })
        .collect()
}

pub(super) fn action(ctx: &SubagentContext, task_id: &str, action: String) {
    update(ctx, task_id, AgentStatus::Running, Some(&action), None);
}

pub(super) fn update(
    ctx: &SubagentContext,
    task_id: &str,
    status: AgentStatus,
    action: Option<&str>,
    receipt: Option<Receipt>,
) {
    let snapshot = {
        let mut all = lock(&TASKS);
        let Some(task) = all
            .get_mut(&ctx.root_id)
            .and_then(|tasks| tasks.iter_mut().find(|t| t.id == task_id))
        else {
            return;
        };
        task.status = status;
        if action.is_some() {
            task.current_action = action.map(str::to_owned);
        }
        if receipt.is_some() {
            task.receipt = receipt;
        }
        task.elapsed_ms = task.started.elapsed().as_millis() as u64;
        task.clone()
    };
    emit(ctx, &snapshot);
}

pub(super) fn emit(ctx: &SubagentContext, task: &AgentTask) {
    let event = SubagentEvent {
        task_id: task.id.clone(),
        parent_id: task.parent_id.clone(),
        role: task.role.as_str().into(),
        title: task.title.clone(),
        status: task.status.as_str().into(),
        depth: task.depth,
        current_action: task.current_action.clone(),
        elapsed_ms: task.elapsed_ms,
        receipt: task
            .receipt
            .as_ref()
            .and_then(|r| serde_json::to_value(r).ok()),
    };
    let _ = ctx.sink.send(StreamChunk::Subagent { event });
}

pub(super) fn tasks(root_id: &str) -> Vec<AgentTask> {
    lock(&TASKS).get(root_id).cloned().unwrap_or_default()
}

pub(super) fn status(root_id: &str) -> Vec<AgentTask> {
    let mut tasks = tasks(root_id);
    for task in &mut tasks {
        if !task.status.is_terminal() {
            task.elapsed_ms = task.started.elapsed().as_millis() as u64;
        }
        super::worktree::refresh_task(task);
    }
    tasks
}

pub(super) fn root_cancel(root_id: &str) -> CancelFlag {
    lock(&ROOTS)
        .get(root_id)
        .map(|r| r.cancel.clone())
        .unwrap_or_default()
}

pub(super) fn root_deadline(root_id: &str) -> Option<Instant> {
    lock(&ROOTS).get(root_id).map(|r| r.deadline)
}

// 同 `prepare`:TOKEN_BUDGET=0(不限)时判定恒不成立,保留条件以便开启预算后生效
#[allow(clippy::absurd_extreme_comparisons)]
pub(super) fn charge_tokens(root_id: &str, amount: u64) -> Result<(), String> {
    let mut roots = lock(&ROOTS);
    let Some(root) = roots.get_mut(root_id) else {
        return Err("任务树预算状态不存在。".into());
    };
    // TOKEN_BUDGET = 0 表示不限；累计记账但不触发取消。
    if TOKEN_BUDGET > 0 && !within_token_budget(root.tokens, amount) {
        root.tokens = TOKEN_BUDGET;
        root.cancel.cancel();
        return Err(format!("任务树 token 预算超过 {TOKEN_BUDGET}，整树中止。"));
    }
    root.tokens = root.tokens.saturating_add(amount);
    Ok(())
}

pub(super) fn depth_allowed(parent_depth: u8) -> bool {
    parent_depth < MAX_DEPTH
}

pub(super) fn within_task_budget(existing: usize, incoming: usize) -> bool {
    existing.saturating_add(incoming) <= MAX_TASKS_PER_ROOT
}

// 同 `prepare`:TOKEN_BUDGET=0(不限)时上界比较恒成立,保留判定以免改变「不限」语义
#[allow(clippy::absurd_extreme_comparisons)]
pub(super) fn within_token_budget(used: u64, incoming: u64) -> bool {
    TOKEN_BUDGET == 0 || used.saturating_add(incoming) <= TOKEN_BUDGET
}

impl From<ReceiptStatus> for AgentStatus {
    fn from(value: ReceiptStatus) -> Self {
        match value {
            ReceiptStatus::Completed => Self::Completed,
            ReceiptStatus::Partial => Self::Partial,
            ReceiptStatus::Failed => Self::Failed,
        }
    }
}
