//! 每轮模型请求前的总超时、上下文治理与候选 Key 准备。

use std::time::{Duration, Instant};

use super::super::super::context_budget::ContextBudget;
use super::super::super::keys::{ChatSpec, key_candidates};
use super::super::context::{context_over_budget, prune_context};
use super::super::run::RunSink;
use super::guards::{remaining_budget, timeout_message};
use super::heartbeat;
use crate::provider::{ChatRequest, rotation::KeyCandidate, rotation::RotationConfig};

#[allow(clippy::too_many_arguments)]
pub(super) async fn round(
    app: &tauri::AppHandle,
    sink: &RunSink,
    req: &mut ChatRequest,
    sub_llm: Option<&crate::provider::SubLlm>,
    session_id: Option<&str>,
    budget: &ContextBudget,
    spec: &ChatSpec,
    cfg: &RotationConfig,
    started: &Instant,
    total_timeout: Duration,
    total_minutes: u32,
) -> Result<Vec<KeyCandidate>, String> {
    // 工具执行同样计入总预算，避免单轮工具卡死绕过上限。
    if remaining_budget(started, total_timeout).is_zero() {
        return Err(timeout_message(total_minutes));
    }
    // 超预算先压缩早期轮次；压缩失败/不可用时仍由 prune_context 硬裁剪。
    if context_over_budget(&req.messages, budget)
        && let Some(llm) = sub_llm
    {
        let _ = heartbeat::during(
            sink,
            "compressing",
            super::super::super::compress::compress_and_persist(
                app,
                session_id,
                &mut req.messages,
                llm,
                budget,
            ),
        )
        .await;
    }
    prune_context(&mut req.messages, budget);
    // 每轮最新完整边界供进程异常退出后恢复；检查点不含 API Key。
    super::super::checkpoint::save(sink.run_id(), session_id, spec, req);
    let cands = key_candidates(&spec.provider_id, &spec.base_url, &spec.model, cfg);
    if cands.is_empty() {
        return Err(format!("provider {} 未配置 API Key", spec.provider_id));
    }
    Ok(cands)
}
