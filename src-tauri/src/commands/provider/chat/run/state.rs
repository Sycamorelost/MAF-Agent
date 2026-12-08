//! 后台 run 状态查询（与事件采集/指标收尾分离）。

use serde::Serialize;

use super::{ChatRunRegistry, RunStatus, SeqChunk, lock_or_recover};

#[derive(Debug, Clone, Serialize)]
pub struct RunStatePayload {
    pub run_id: String,
    pub status: RunStatus,
    pub chunks: Vec<SeqChunk>,
    pub truncated: bool,
}

/// 查询 run 状态与 `after_seq` 之后的 chunk；内存 miss 时从最近完整请求边界恢复。
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub fn chat_run_state(
    state: tauri::State<'_, ChatRunRegistry>,
    rotation_state: tauri::State<'_, crate::provider::rotation::RotationState>,
    cancel_state: tauri::State<'_, crate::commands::provider::StreamCancelState>,
    mcp_runtime: tauri::State<'_, crate::mcp::McpRuntime>,
    approval_store: tauri::State<'_, crate::mcp::ApprovalStore>,
    decision_store: tauri::State<'_, crate::decision::DecisionStore>,
    app: tauri::AppHandle,
    run_id: String,
    after_seq: Option<u64>,
) -> Result<RunStatePayload, String> {
    let entry = {
        let mut map = lock_or_recover(&state.runs);
        ChatRunRegistry::prune(&mut map);
        map.get(&run_id).cloned()
    };
    let entry = match entry {
        Some(entry) => entry,
        None => {
            let checkpoint = super::super::checkpoint::load(&run_id)?
                .ok_or_else(|| "run 不存在或已过期".to_string())?;
            super::super::recovery::resume(
                checkpoint,
                &state,
                &rotation_state,
                &cancel_state,
                &mcp_runtime,
                &approval_store,
                &decision_store,
                app,
            )?;
            let map = lock_or_recover(&state.runs);
            map.get(&run_id)
                .cloned()
                .ok_or_else(|| "run 恢复后登记失败".to_string())?
        }
    };
    let (chunks, truncated) = entry.snapshot(after_seq.unwrap_or(0));
    Ok(RunStatePayload {
        run_id,
        status: entry.status(),
        chunks,
        truncated,
    })
}
