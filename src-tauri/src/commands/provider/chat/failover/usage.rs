//! 用量落库:成功流的成本归因,以及失败/限流尝试的记录。

use super::super::super::keys::ChatSpec;
use super::super::super::pricing::cost_nano_of;
use super::Attribution;
use crate::db::usage::{self, UsageRecord};
use crate::provider::CacheUsage;
use crate::provider::rotation::KeyCandidate;
use std::time::Instant;

/// 流正常结束后落一条用量记录(含成本归因)。
#[allow(clippy::too_many_arguments)]
pub(super) async fn record_success(
    request_id: &str,
    started: &Instant,
    spec: &ChatSpec,
    cand: &KeyCandidate,
    provider_name: Option<String>,
    label: Option<String>,
    masked: String,
    attr: &Attribution,
    toks: (Option<u32>, Option<u32>, Option<u32>),
    reasoning_toks: Option<u32>,
    cache: CacheUsage,
    first_token_ms: Option<i64>,
    stream_err: Option<&String>,
) -> Option<i64> {
    // 成本(纳元):有定价但 token 不足无法拆分时记 unpriced,不写 0 元假账
    let cost_nano = attr
        .pricing
        .as_ref()
        .and_then(|p| cost_nano_of(p, toks.0, toks.1, cache.cached_tokens));
    let (pricing_snapshot, cost_source) = match (&attr.pricing, cost_nano) {
        (Some(p), Some(_)) => (Some(p.snapshot.clone()), Some(p.source.clone())),
        (Some(p), None) => (Some(p.snapshot.clone()), Some("unpriced".into())),
        (None, _) => (None, Some("none".into())),
    };
    let rec = UsageRecord {
        request_id: request_id.to_string(),
        session_id: attr.session_id.clone(),
        provider_id: cand.provider_id.clone(),
        provider_name,
        model_id: spec.model.clone(),
        slot_id: cand.slot,
        slot_label: label,
        key_masked: Some(masked),
        status: if stream_err.is_none() {
            "success"
        } else {
            "failed"
        }
        .into(),
        error_kind: stream_err.as_ref().map(|_| "stream".to_string()),
        input_tokens: toks.0,
        output_tokens: toks.1,
        total_tokens: toks.2,
        reasoning_tokens: reasoning_toks,
        cached_tokens: cache.cached_tokens,
        cache_write_tokens: cache.cache_write_tokens,
        uncached_input_tokens: cache.uncached_input_tokens,
        cache_mode: Some(cache.cache_mode.as_str().to_string()),
        first_token_ms,
        total_ms: Some(started.elapsed().as_millis() as i64),
        agent_id: attr.agent_id.clone(),
        agent_name: attr.agent_name.clone(),
        cost_nano,
        pricing_snapshot,
        cost_source,
    };
    usage::record_async(rec).await;
    cost_nano
}

/// 一次失败(含限流)尝试的记录。
// 记录字段来自 failover 各层上下文(请求/候选/归属),拆分只在内部调用,签名保持现状
#[allow(clippy::too_many_arguments)]
pub(super) async fn record_failure(
    request_id: &str,
    started: &Instant,
    spec: &ChatSpec,
    cand: &KeyCandidate,
    provider_name: Option<String>,
    label: Option<String>,
    masked: String,
    attr: &Attribution,
    kind: &str,
) {
    let rec = UsageRecord {
        request_id: request_id.to_string(),
        session_id: attr.session_id.clone(),
        provider_id: cand.provider_id.clone(),
        provider_name,
        model_id: spec.model.clone(),
        slot_id: cand.slot,
        slot_label: label,
        key_masked: Some(masked),
        status: if kind == "rate_limited" {
            "rate_limited"
        } else {
            "failed"
        }
        .into(),
        error_kind: Some(kind.to_string()),
        total_ms: Some(started.elapsed().as_millis() as i64),
        agent_id: attr.agent_id.clone(),
        agent_name: attr.agent_name.clone(),
        cost_source: Some("none".into()),
        ..Default::default()
    };
    usage::record_async(rec).await;
}
