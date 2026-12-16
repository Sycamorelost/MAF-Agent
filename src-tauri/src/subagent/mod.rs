//! 隔离上下文子代理：任务树、角色运行器与结构化回执。

pub(crate) mod custom;
mod journal;
mod manager;
pub mod receipt;
pub mod registry;
pub(crate) mod router;
mod runner;
mod scheduler;
mod scope;
pub mod worktree;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::commands::provider::chat::run::RunSink;
use crate::mcp::{ApprovalStore, McpRuntime};
use crate::provider::SubLlm;

pub use receipt::Receipt;

/// 子代理角色；序列化值与工具参数、前端任务树保持一致。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    #[default]
    Explorer,
    Worker,
    Reviewer,
    /// P2-2:计划契约师——拆解需求与验收步骤(暂只读,后续接 todo_write)。
    Planner,
    /// P2-2:文献检索员——检索与引用核验(只读)。
    Researcher,
    /// P2-2:文学撰写员——长文写作(可写,不跑测试/shell)。
    Writer,
    /// P2-2:运行运维员——启停 DevServer 与跑验证命令(shell/test,不写文件)。
    DevOps,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Explorer => "explorer",
            Self::Worker => "worker",
            Self::Reviewer => "reviewer",
            Self::Planner => "planner",
            Self::Researcher => "researcher",
            Self::Writer => "writer",
            Self::DevOps => "devops",
        }
    }

    pub(crate) fn is_readonly(self) -> bool {
        !matches!(self, Self::Worker | Self::Writer | Self::DevOps)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Isolation {
    Worktree,
}

/// 主代理提交的一个独立子任务。新增字段均有默认值，旧 JSON 无需修改。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSpawn {
    #[serde(default)]
    pub role: Role,
    #[serde(default)]
    pub title: String,
    pub task: String,
    #[serde(default)]
    pub scope: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default)]
    pub background: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub isolation: Option<Isolation>,
    #[serde(skip)]
    pub(crate) definition: Option<custom::AgentDefinition>,
}

/// 任务状态机。每次迁移都会广播 SubagentEvent。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentStatus {
    Queued,
    Running,
    Waiting,
    Completed,
    Partial,
    Failed,
    Cancelled,
}

impl AgentStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Waiting => "waiting",
            Self::Completed => "completed",
            Self::Partial => "partial",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub(crate) fn is_terminal(self) -> bool {
        !matches!(self, Self::Queued | Self::Running | Self::Waiting)
    }
}

/// 子任务快照；既作为 spawn 返回值，也作为 agent_status 的返回元素。
#[derive(Debug, Clone, Serialize)]
pub struct AgentTask {
    /// 保留旧字段 id，同时提供与事件协议一致的 task_id。
    pub id: String,
    pub task_id: String,
    pub parent_id: Option<String>,
    pub role: Role,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub title: String,
    pub status: AgentStatus,
    pub background: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isolation: Option<Isolation>,
    pub depth: u8,
    pub scope: Vec<String>,
    pub receipt: Option<Receipt>,
    pub elapsed_ms: u64,
    pub current_action: Option<String>,
    #[serde(skip)]
    pub(crate) started: Instant,
}

/// 一次主 run 委派所需全部依赖。克隆只复制句柄，不复制运行时状态。
#[derive(Clone)]
pub struct SubagentContext {
    pub app: AppHandle,
    pub run_id: String,
    pub root_id: String,
    pub session_id: Option<String>,
    pub data_dir: PathBuf,
    pub runtime: McpRuntime,
    pub approval: ApprovalStore,
    pub sink: RunSink,
    pub llm: Arc<SubLlm>,
    /// 主代理为 0；直接子任务为 1，最大允许到 2。
    pub depth: u8,
    pub deadline: Instant,
}

/// 主代理工具调度上下文；同一 run 的多次委派共享 root_id 与整树预算。
#[allow(clippy::too_many_arguments)]
pub(crate) fn context(
    app: &AppHandle,
    sink: &RunSink,
    runtime: &McpRuntime,
    approval: &ApprovalStore,
    data_dir: PathBuf,
    session_id: Option<&str>,
    llm: &SubLlm,
    deadline: Instant,
) -> SubagentContext {
    SubagentContext {
        app: app.clone(),
        run_id: sink.run_id().into(),
        root_id: sink.run_id().into(),
        session_id: session_id.map(str::to_owned),
        data_dir,
        runtime: runtime.clone(),
        approval: approval.clone(),
        sink: sink.clone(),
        llm: Arc::new(llm.clone()),
        depth: 0,
        deadline,
    }
}

/// 创建一批子代理；默认等待全部结束，background 任务立即返回并独立运行。
pub async fn spawn(ctx: &SubagentContext, tasks: Vec<AgentSpawn>) -> Vec<AgentTask> {
    scheduler::spawn(ctx, tasks).await
}

/// 显式验收后合并或丢弃隔离 worktree；冲突与清理失败不会删除隔离目录。
pub async fn worktree_action(
    root_id: String,
    task_id: String,
    action: String,
) -> Result<serde_json::Value, String> {
    tokio::task::spawn_blocking(move || worktree::action(&root_id, &task_id, &action))
        .await
        .map_err(|e| format!("worktree 操作线程异常:{e}"))?
}

/// 拥有上下文的 boxed 入口，打断「runner → 工具路由 → manager」的异步类型递归。
pub(crate) fn spawn_owned(
    ctx: SubagentContext,
    tasks: Vec<AgentSpawn>,
) -> futures::future::BoxFuture<'static, Vec<AgentTask>> {
    Box::pin(async move { spawn(&ctx, tasks).await })
}

/// 查询指定 root 的完整任务树快照。
pub fn status(root_id: &str) -> Vec<AgentTask> {
    manager::status(root_id)
}

#[cfg(test)]
mod background_tests;
#[cfg(test)]
mod custom_tests;
#[cfg(test)]
mod execution_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod worktree_tests;
