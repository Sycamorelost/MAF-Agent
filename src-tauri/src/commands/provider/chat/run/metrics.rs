//! 单次 chat run 的运行指标：在合并后的事件出口采集，终态写入 session_events。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use serde::Serialize;

use super::RunStatus;
use crate::provider::StreamChunk;

const PAYLOAD_MAX_CHARS: usize = 4_000;

pub(super) type MetricsWriter = Arc<dyn Fn(Option<&str>, &str) + Send + Sync>;

pub(super) fn event_log_writer() -> MetricsWriter {
    Arc::new(|session_id, payload| {
        crate::db::events::append(session_id, "run_metrics", payload);
    })
}

#[derive(Debug, Clone, Serialize)]
struct ToolMetric {
    tool_call_id: String,
    name: String,
    elapsed_ms: Option<u64>,
    ok: bool,
    status: &'static str,
}

/// 仅采集聚合指标，不保存正文、思考或工具参数。
pub(super) struct RunMetrics {
    run_id: String,
    started: Instant,
    ttft_ms: Option<u64>,
    event_count: u64,
    model_rounds: u32,
    tool_rounds: u32,
    tools: Vec<ToolMetric>,
    tool_indexes: HashMap<String, usize>,
    tool_started: HashMap<String, Instant>,
    input_tokens: u64,
    output_tokens: u64,
    estimated_rounds: u32,
    cost_nano: i64,
    priced_rounds: u32,
    written: bool,
    writer: MetricsWriter,
}

impl RunMetrics {
    pub(super) fn new(run_id: String) -> Self {
        Self::with_writer(run_id, event_log_writer())
    }

    pub(super) fn with_writer(run_id: String, writer: MetricsWriter) -> Self {
        Self {
            run_id,
            started: Instant::now(),
            ttft_ms: None,
            event_count: 0,
            model_rounds: 0,
            tool_rounds: 0,
            tools: Vec::new(),
            tool_indexes: HashMap::new(),
            tool_started: HashMap::new(),
            input_tokens: 0,
            output_tokens: 0,
            estimated_rounds: 0,
            cost_nano: 0,
            priced_rounds: 0,
            written: false,
            writer,
        }
    }

    pub(super) fn observe(&mut self, chunk: &StreamChunk) {
        self.event_count = self.event_count.saturating_add(1);
        match chunk {
            StreamChunk::Delta { content } | StreamChunk::Reasoning { content }
                if !content.is_empty() && self.ttft_ms.is_none() =>
            {
                self.ttft_ms = Some(self.elapsed_ms());
            }
            StreamChunk::ToolCallStarted {
                tool_call_id,
                tool_name,
                ..
            } => self.tool_started(tool_call_id, tool_name),
            StreamChunk::ToolCallResult {
                tool_call_id,
                tool_name,
                ok,
                elapsed_ms,
                ..
            } => self.tool_finished(tool_call_id, tool_name, *ok, *elapsed_ms),
            _ => {}
        }
    }

    pub(super) fn first_token(&mut self) {
        if self.ttft_ms.is_none() {
            self.ttft_ms = Some(self.elapsed_ms());
        }
    }

    pub(super) fn tool_round(&mut self) {
        self.tool_rounds = self.tool_rounds.saturating_add(1);
    }

    pub(super) fn usage(
        &mut self,
        input: u64,
        output: u64,
        cost_nano: Option<i64>,
        estimated: bool,
    ) {
        self.model_rounds = self.model_rounds.saturating_add(1);
        self.input_tokens = self.input_tokens.saturating_add(input);
        self.output_tokens = self.output_tokens.saturating_add(output);
        if estimated {
            self.estimated_rounds = self.estimated_rounds.saturating_add(1);
        }
        if let Some(cost) = cost_nano {
            self.cost_nano = self.cost_nano.saturating_add(cost.max(0));
            self.priced_rounds = self.priced_rounds.saturating_add(1);
        }
    }

    fn elapsed_ms(&self) -> u64 {
        self.started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64
    }

    fn tool_started(&mut self, id: &str, name: &str) {
        self.tool_started.insert(id.to_string(), Instant::now());
        if self.tool_indexes.contains_key(id) {
            return;
        }
        let index = self.tools.len();
        self.tool_indexes.insert(id.to_string(), index);
        self.tools.push(ToolMetric {
            tool_call_id: id.to_string(),
            name: name.to_string(),
            elapsed_ms: None,
            ok: false,
            status: "running",
        });
    }

    fn tool_finished(&mut self, id: &str, name: &str, ok: bool, elapsed_ms: Option<u64>) {
        let measured = elapsed_ms.or_else(|| {
            self.tool_started
                .remove(id)
                .map(|started| started.elapsed().as_millis() as u64)
        });
        let Some(index) = self.tool_indexes.get(id).copied() else {
            self.tool_started(id, name);
            self.tool_finished(id, name, ok, measured);
            return;
        };
        let tool = &mut self.tools[index];
        tool.elapsed_ms = measured;
        tool.ok = ok;
        tool.status = if ok { "success" } else { "failed" };
    }

    /// 收尾幂等；事件广播与指标落库的幂等标记分别维护，避免重复 finish 丢写。
    pub(super) fn finish(&mut self, session_id: Option<&str>, status: RunStatus) {
        if self.written {
            return;
        }
        self.written = true;
        let interrupted = if status == RunStatus::Cancelled {
            "cancelled"
        } else {
            "interrupted"
        };
        for tool in &mut self.tools {
            if tool.status == "running" {
                tool.status = interrupted;
                tool.elapsed_ms = self
                    .tool_started
                    .remove(&tool.tool_call_id)
                    .map(|started| started.elapsed().as_millis() as u64)
                    .or(Some(0));
            }
        }
        (self.writer)(session_id, &self.payload(status));
    }

    /// 先保留完整聚合，再按容量保留前面的工具明细；绝不依赖 SQL 层硬截断 JSON。
    fn payload(&self, status: RunStatus) -> String {
        let total_tools = self.tools.len();
        let tool_calls_ok = self.tools.iter().filter(|t| t.ok).count();
        let tool_elapsed_ms = self
            .tools
            .iter()
            .fold(0u64, |sum, t| sum.saturating_add(t.elapsed_ms.unwrap_or(0)));
        let mut tools = self.tools.clone();
        loop {
            let omitted = total_tools - tools.len();
            let value = serde_json::json!({
                "run_id": self.run_id,
                "status": status,
                "ttft_ms": self.ttft_ms,
                "total_ms": self.elapsed_ms(),
                "event_count": self.event_count,
                "model_rounds": self.model_rounds,
                "tool_rounds": self.tool_rounds,
                "tool_calls": total_tools,
                "tool_calls_ok": tool_calls_ok,
                "tool_calls_failed": total_tools - tool_calls_ok,
                "tool_elapsed_ms": tool_elapsed_ms,
                "input_tokens": self.input_tokens,
                "output_tokens": self.output_tokens,
                "total_tokens": self.input_tokens.saturating_add(self.output_tokens),
                "estimated_rounds": self.estimated_rounds,
                "cost_nano": (self.priced_rounds > 0).then_some(self.cost_nano),
                "cost_complete": (self.model_rounds > 0)
                    .then_some(self.priced_rounds == self.model_rounds),
                "tools": tools,
                "tools_truncated": omitted > 0,
                "omitted_tools": omitted,
            });
            let text = value.to_string();
            if text.chars().count() <= PAYLOAD_MAX_CHARS || tools.is_empty() {
                return text;
            }
            tools.pop();
        }
    }
}
