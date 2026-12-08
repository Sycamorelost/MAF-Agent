//! 进程重启后的 run 恢复：从最近完整请求边界重新执行，不续接旧 HTTP 流。

use tauri::AppHandle;

use super::super::keys::order_slots;
use super::super::pricing::{agent_of_session, pricing_for};
use super::super::stream::StreamCancelState;
use super::checkpoint::RunCheckpoint;
use super::failover::{Attribution, spawn_chat_with_failover};
use super::run::ChatRunRegistry;
use crate::provider::StreamChunk;
use crate::provider::rotation::{self, RotationState};

/// 恢复取消、Key 轮换、MCP、审批与事件广播；调用方负责已确认内存中不存在该 run。
#[allow(clippy::too_many_arguments)]
pub(crate) fn resume(
    checkpoint: RunCheckpoint,
    runs: &ChatRunRegistry,
    rotation_state: &RotationState,
    cancel_state: &StreamCancelState,
    mcp_runtime: &crate::mcp::McpRuntime,
    approval_store: &crate::mcp::ApprovalStore,
    decision_store: &crate::decision::DecisionStore,
    app: AppHandle,
) -> Result<(), String> {
    let RunCheckpoint {
        run_id,
        session_id,
        spec,
        req,
        ..
    } = checkpoint;
    let cfg = rotation::config_for(&spec.provider_id);
    if order_slots(
        &crate::provider::keychain::list_slots(&spec.provider_id).unwrap_or_default(),
        &cfg,
    )
    .is_empty()
    {
        return Err(format!(
            "无法恢复 run：provider {} 未配置 API Key",
            spec.provider_id
        ));
    }
    let session_id = Some(session_id);
    let sink = runs.start(app.clone(), run_id.clone(), session_id.clone())?;
    let (_, cancel_rx) = cancel_state.register(&run_id);
    let agent = agent_of_session(session_id.as_deref().unwrap_or_default());
    let pricing = pricing_for(&spec.provider_id, &spec.model);
    let _ = sink.send(StreamChunk::Phase {
        phase: "resuming".into(),
    });
    spawn_chat_with_failover(
        spec,
        req,
        sink,
        rotation_state.clone(),
        cfg,
        Attribution {
            session_id,
            agent_id: agent.0,
            agent_name: agent.1,
            pricing,
        },
        cancel_state.clone(),
        run_id,
        cancel_rx,
        app,
        mcp_runtime.clone(),
        approval_store.clone(),
        decision_store.clone(),
    );
    Ok(())
}
