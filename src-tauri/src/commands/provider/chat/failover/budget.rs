//! 单次主对话 run 的 token / 费用预算；与子代理整树预算完全独立。

use super::super::super::context_budget::{estimate_tokens, messages_tokens, tools_tokens};
use super::super::super::pricing::{PricingCtx, price_tokens_nano};
use super::super::run::RunSink;
use crate::provider::{ChatRequest, ToolCall};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct RunUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cost_nano: i64,
}

impl RunUsage {
    fn add(&mut self, delta: UsageDelta) {
        self.input_tokens = self.input_tokens.saturating_add(delta.input_tokens);
        self.output_tokens = self.output_tokens.saturating_add(delta.output_tokens);
        if let Some(cost) = delta.cost_nano {
            self.cost_nano = self.cost_nano.saturating_add(cost.max(0));
        }
    }

    fn total_tokens(self) -> u64 {
        self.input_tokens.saturating_add(self.output_tokens)
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct RunBudget {
    pub token_limit: u64,
    pub cost_limit_nano: i64,
}

impl RunBudget {
    pub fn load() -> Self {
        let (token_limit, cost_limit_nano) = crate::settings::run_budget();
        Self {
            token_limit,
            cost_limit_nano,
        }
    }

    pub fn is_enabled(self) -> bool {
        self.token_limit > 0 || self.cost_limit_nano > 0
    }

    fn breach(self, usage: RunUsage) -> Option<String> {
        if self.token_limit > 0 && usage.total_tokens() >= self.token_limit {
            return Some(format!(
                "单次运行 Token 预算已达上限：已使用 {} / {} tokens（输入 {}，输出 {}）。已停止后续模型请求与尚未执行的工具。",
                usage.total_tokens(),
                self.token_limit,
                usage.input_tokens,
                usage.output_tokens
            ));
        }
        if self.cost_limit_nano > 0 && usage.cost_nano >= self.cost_limit_nano {
            return Some(format!(
                "单次运行费用预算已达上限：已使用 {} / {} 元。已停止后续模型请求与尚未执行的工具。",
                yuan(usage.cost_nano),
                yuan(self.cost_limit_nano)
            ));
        }
        None
    }
}

fn yuan(nano: i64) -> String {
    let value = nano.max(0);
    format!("{}.{:09}", value / 1_000_000_000, value % 1_000_000_000)
}

#[derive(Debug, Clone, Copy)]
pub(super) struct UsageDelta {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cost_nano: Option<i64>,
    pub estimated: bool,
}

/// 优先使用厂商 input/output；只给 total 时先拆分，再对仍缺失部分使用现有 BPE 估算。
/// 输入估算不扣缓存，输出包含正文、思考与工具调用参数，避免预算口径偏乐观。
#[allow(clippy::too_many_arguments)]
pub(super) fn usage_delta(
    req: &ChatRequest,
    assistant: &str,
    reasoning: &str,
    calls: Option<&[ToolCall]>,
    toks: (Option<u32>, Option<u32>, Option<u32>),
    cached: Option<u32>,
    actual_cost: Option<i64>,
    pricing: Option<&PricingCtx>,
) -> UsageDelta {
    let mut input = toks.0.map(u64::from);
    let mut output = toks.1.map(u64::from);
    let total = toks.2.map(u64::from);
    if input.is_none()
        && let (Some(total), Some(output)) = (total, output)
        && total >= output
    {
        input = Some(total - output);
    }
    if output.is_none()
        && let (Some(total), Some(input)) = (total, input)
        && total >= input
    {
        output = Some(total - input);
    }
    let estimated = input.is_none() || output.is_none();
    let model = Some(req.model.as_str());
    let input_estimate = messages_tokens(&req.messages, model).saturating_add(tools_tokens(
        req.tools.as_deref().unwrap_or_default(),
        model,
    ));
    let mut output_text = format!("{assistant}\n{reasoning}");
    if let Some(calls) = calls {
        output_text.push_str(&serde_json::to_string(calls).unwrap_or_default());
    }
    let output_estimate = estimate_tokens(&output_text, model);
    let input_tokens = input.unwrap_or(input_estimate as u64);
    let output_tokens = output.unwrap_or(output_estimate as u64);
    let split_missing = toks.0.is_none() || toks.1.is_none();
    let effective_cost = if split_missing {
        pricing.and_then(|p| {
            price_tokens_nano(
                p,
                input_tokens.min(i64::MAX as u64) as i64,
                output_tokens.min(i64::MAX as u64) as i64,
                i64::from(cached.unwrap_or(0)),
            )
        })
    } else {
        None
    };
    UsageDelta {
        input_tokens,
        output_tokens,
        cost_nano: if split_missing {
            effective_cost.or(actual_cost)
        } else {
            actual_cost
        },
        estimated,
    }
}

/// 记录本轮用量并返回预算错误；调用方收到 Some 后不得再执行工具或请求模型。
pub(super) fn account(
    sink: &RunSink,
    totals: &mut RunUsage,
    budget: RunBudget,
    delta: UsageDelta,
) -> Option<String> {
    totals.add(delta);
    sink.record_usage(
        delta.input_tokens,
        delta.output_tokens,
        delta.cost_nano,
        delta.estimated,
    );
    budget.breach(*totals)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::ChatMessage;

    fn request() -> ChatRequest {
        ChatRequest {
            model: "gpt-4".into(),
            messages: vec![ChatMessage {
                role: "user".into(),
                content: "请解释这段文字".into(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn exact_limit_and_overflow_stop_and_zero_is_unlimited() {
        let budget = RunBudget {
            token_limit: 100,
            cost_limit_nano: 0,
        };
        assert!(budget.breach(RunUsage::default()).is_none());
        let exact = RunUsage {
            input_tokens: 60,
            output_tokens: 40,
            cost_nano: 0,
        };
        assert!(budget.breach(exact).unwrap().contains("100 / 100"));
        let over = RunUsage {
            output_tokens: 41,
            ..exact
        };
        assert!(budget.breach(over).is_some());
        let unlimited = RunBudget {
            token_limit: 0,
            cost_limit_nano: 0,
        };
        assert!(unlimited.breach(over).is_none());
    }

    #[test]
    fn exact_cost_limit_reports_cost_and_usage() {
        let budget = RunBudget {
            token_limit: 0,
            cost_limit_nano: 1_500_000_000,
        };
        let error = budget
            .breach(RunUsage {
                cost_nano: 1_500_000_000,
                ..Default::default()
            })
            .unwrap();
        assert!(error.contains("费用预算"));
        assert!(error.contains("1.500000000 / 1.500000000 元"));
        let over = budget.breach(RunUsage {
            cost_nano: 1_500_000_001,
            ..Default::default()
        });
        assert!(over.unwrap().contains("1.500000001 / 1.500000000 元"));
    }

    #[test]
    fn missing_vendor_tokens_use_existing_estimator() {
        let delta = usage_delta(
            &request(),
            "正文答案",
            "思考过程",
            None,
            (None, None, None),
            None,
            None,
            None,
        );
        assert!(delta.estimated);
        assert!(delta.input_tokens > 0);
        assert!(delta.output_tokens > 0);
    }

    #[test]
    fn vendor_total_splits_before_estimating() {
        let delta = usage_delta(
            &request(),
            "ignored",
            "",
            None,
            (None, Some(12), Some(42)),
            None,
            None,
            None,
        );
        assert_eq!(delta.input_tokens, 30);
        assert_eq!(delta.output_tokens, 12);
        assert!(!delta.estimated);
    }
}
