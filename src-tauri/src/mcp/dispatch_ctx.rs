//! dispatcher 的上下文与结果结构(拆出以保持 `dispatcher.rs` ≤400 行)。

use std::path::Path;

use crate::commands::provider::chat::run::RunSink;
use crate::provider::ChatMessage;

use super::approval::ApprovalStore;
use super::dispatch_support::ToolExecution;
use super::runtime::McpRuntime;

#[derive(Debug)]
pub struct ToolDispatchOutcome {
    pub new_messages: Vec<ChatMessage>,
    pub all_ok: bool,
    pub denied: bool,
    pub write_calls: usize,
    pub cancelled: bool,
    /// 各工具实际执行参数与结果，按 tool_calls 原序排列；仅供内部验证逻辑消费。
    pub executions: Vec<ToolExecution>,
}

pub struct DispatchCtx<'a> {
    pub app: &'a tauri::AppHandle,
    pub runtime: &'a McpRuntime,
    pub approval: &'a ApprovalStore,
    /// 需求决策通道;子代理等无用户上下文调用方传 None(按自动决策继续)。
    pub decisions: Option<&'a crate::decision::DecisionStore>,
    pub data_dir: &'a Path,
    pub sink: &'a RunSink,
    pub cancel: &'a crate::cancel::CancelFlag,
    pub deadline: std::time::Instant,
    pub session_id: Option<&'a str>,
    pub sub_llm: Option<&'a crate::provider::SubLlm>,
}
