//! 连接失败后的回退与轮换决策，保持主循环只负责执行决策。

use std::time::Instant;

use super::super::super::failover::{
    cooldown_for, error_kind, is_reasoning_rejected, is_retryable, is_stream_options_rejected,
};
use super::super::super::keys::ChatSpec;
use super::types::Attribution;
use super::usage::record_failure;
use crate::provider::{
    ChatRequest, ProviderError,
    rotation::{KeyCandidate, RotationState},
};

pub(super) enum FailureAction {
    RetrySame,
    NextKey,
    Stop,
}

pub(super) struct FailureDecision {
    pub action: FailureAction,
    pub error: String,
    pub cooldown_secs: Option<u64>,
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn decide(
    e: ProviderError,
    req: &mut ChatRequest,
    stream_options: &mut bool,
    request_id: &str,
    started: &Instant,
    spec: &ChatSpec,
    cand: &KeyCandidate,
    provider_name: Option<String>,
    label: Option<String>,
    masked: String,
    attr: &Attribution,
    configured_cooldown: u64,
) -> FailureDecision {
    if req.reasoning.is_some() && is_reasoning_rejected(&e) {
        req.reasoning = None;
        return FailureDecision {
            action: FailureAction::RetrySame,
            error: e.to_string(),
            cooldown_secs: None,
        };
    }
    if *stream_options && is_stream_options_rejected(&e) {
        *stream_options = false;
        return FailureDecision {
            action: FailureAction::RetrySame,
            error: e.to_string(),
            cooldown_secs: None,
        };
    }
    let retryable = is_retryable(&e);
    let kind = error_kind(&e);
    record_failure(
        request_id,
        started,
        spec,
        cand,
        provider_name,
        label,
        masked,
        attr,
        kind,
    )
    .await;
    FailureDecision {
        action: if retryable {
            FailureAction::NextKey
        } else {
            FailureAction::Stop
        },
        cooldown_secs: retryable.then(|| cooldown_for(&e, configured_cooldown)),
        error: e.to_string(),
    }
}

/// 应用决策；返回 true 表示致命错误，主循环停止尝试其他 Key。
pub(super) fn apply(
    decision: &FailureDecision,
    state: &RotationState,
    group: &str,
    cand: &KeyCandidate,
    cands: &mut Vec<KeyCandidate>,
    fallback: &mut Option<KeyCandidate>,
) -> bool {
    match decision.action {
        FailureAction::RetrySame => *fallback = Some(cand.clone()),
        FailureAction::Stop => return true,
        FailureAction::NextKey => {
            state.mark_cooldown_secs(
                group,
                &cand.provider_id,
                cand.slot,
                decision.cooldown_secs.unwrap_or(1),
            );
            cands.retain(|c| c.cooldown_key() != cand.cooldown_key());
        }
    }
    false
}
