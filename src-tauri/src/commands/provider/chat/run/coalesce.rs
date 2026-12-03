//! RunSink 的纯合并缓冲：固定窗口、有序输出，不依赖 Tauri runtime。

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::provider::StreamChunk;

const COALESCE_WINDOW: Duration = Duration::from_millis(40);
const MAX_BUFFER_BYTES: usize = 16 * 1024;

#[derive(Default)]
pub(super) struct CoalesceBuffer {
    pending: VecDeque<PendingChunk>,
    bytes: usize,
    flush_at: Option<Instant>,
}

pub(super) struct CoalesceUpdate {
    pub chunks: Vec<StreamChunk>,
    pub flush_at: Option<Instant>,
}

impl CoalesceBuffer {
    /// 非合并事件随本次调用立即返回，且排在此前缓冲之后。
    pub fn push(&mut self, chunk: StreamChunk, now: Instant) -> CoalesceUpdate {
        let mut chunks = self.flush_if_due(now);
        match PendingChunk::new(chunk) {
            Ok(next) => {
                if self.flush_at.is_none() {
                    self.flush_at = Some(now + COALESCE_WINDOW);
                }
                let merged = match self.pending.back_mut() {
                    Some(last) => last.merge(next),
                    None => Err(next),
                };
                match merged {
                    Ok(added) => self.bytes += added,
                    Err(next) => {
                        self.bytes += next.size();
                        self.pending.push_back(next);
                    }
                }
                if self.bytes >= MAX_BUFFER_BYTES {
                    chunks.extend(self.flush());
                }
            }
            Err(immediate) => {
                chunks.extend(self.flush());
                chunks.push(immediate);
            }
        }
        CoalesceUpdate {
            chunks,
            flush_at: self.flush_at,
        }
    }

    pub fn flush_if_due(&mut self, now: Instant) -> Vec<StreamChunk> {
        if self.flush_at.is_some_and(|at| at <= now) {
            self.flush()
        } else {
            Vec::new()
        }
    }

    pub fn flush(&mut self) -> Vec<StreamChunk> {
        self.bytes = 0;
        self.flush_at = None;
        self.pending
            .drain(..)
            .map(PendingChunk::into_chunk)
            .collect()
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.flush_at
    }
}

enum PendingChunk {
    Delta(String),
    Reasoning(String),
    ToolProgress { id: String, content: String },
}

impl PendingChunk {
    // Err 原样交还被调用方(非合并事件立即下发),Box 会改变调用方的匹配形态
    #[allow(clippy::result_large_err)]
    fn new(chunk: StreamChunk) -> Result<Self, StreamChunk> {
        match chunk {
            StreamChunk::Delta { content } => Ok(Self::Delta(content)),
            StreamChunk::Reasoning { content } => Ok(Self::Reasoning(content)),
            StreamChunk::ToolProgress {
                tool_call_id,
                chunk,
            } => Ok(Self::ToolProgress {
                id: tool_call_id,
                content: chunk,
            }),
            other => Err(other),
        }
    }

    fn size(&self) -> usize {
        match self {
            Self::Delta(s) | Self::Reasoning(s) => s.len(),
            Self::ToolProgress { id, content } => id.len() + content.len(),
        }
    }

    /// 只合并队尾的同类事件；ToolProgress 还必须属于同一个工具调用。
    /// 返回新增字节数；不能合并时原样交还 next，调用方将其追加到队尾。
    fn merge(&mut self, next: Self) -> Result<usize, Self> {
        match (self, next) {
            (Self::Delta(current), Self::Delta(next)) => {
                let added = next.len();
                current.push_str(&next);
                Ok(added)
            }
            (Self::Reasoning(current), Self::Reasoning(next)) => {
                let added = next.len();
                current.push_str(&next);
                Ok(added)
            }
            (
                Self::ToolProgress {
                    id: current_id,
                    content: current,
                },
                Self::ToolProgress { id, content },
            ) if current_id.as_str() == id.as_str() => {
                let added = content.len();
                current.push_str(&content);
                Ok(added)
            }
            (_, next) => Err(next),
        }
    }

    fn into_chunk(self) -> StreamChunk {
        match self {
            Self::Delta(content) => StreamChunk::Delta { content },
            Self::Reasoning(content) => StreamChunk::Reasoning { content },
            Self::ToolProgress { id, content } => StreamChunk::ToolProgress {
                tool_call_id: id,
                chunk: content,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delta(text: &str) -> StreamChunk {
        StreamChunk::Delta {
            content: text.into(),
        }
    }

    fn reasoning(text: &str) -> StreamChunk {
        StreamChunk::Reasoning {
            content: text.into(),
        }
    }

    fn progress(id: &str, text: &str) -> StreamChunk {
        StreamChunk::ToolProgress {
            tool_call_id: id.into(),
            chunk: text.into(),
        }
    }

    #[test]
    fn fixed_40ms_window_is_not_extended_by_later_chunks() {
        let start = Instant::now();
        let mut buffer = CoalesceBuffer::default();
        let first = buffer.push(delta("a"), start);
        assert!(first.chunks.is_empty());
        assert_eq!(first.flush_at, Some(start + COALESCE_WINDOW));
        let second = buffer.push(delta("b"), start + Duration::from_millis(20));
        assert_eq!(second.flush_at, first.flush_at);
        assert!(
            buffer
                .flush_if_due(start + Duration::from_millis(39))
                .is_empty()
        );
        let out = buffer.flush_if_due(start + COALESCE_WINDOW);
        assert_eq!(out.len(), 1);
        assert!(matches!(&out[0], StreamChunk::Delta { content } if content == "ab"));
    }

    #[test]
    fn delta_and_reasoning_stay_separate_and_ordered() {
        let now = Instant::now();
        let mut buffer = CoalesceBuffer::default();
        for chunk in [
            delta("a"),
            delta("b"),
            reasoning("r"),
            reasoning("s"),
            delta("c"),
        ] {
            buffer.push(chunk, now);
        }
        let out = buffer.flush();
        assert_eq!(out.len(), 3);
        assert!(matches!(&out[0], StreamChunk::Delta { content } if content == "ab"));
        assert!(matches!(&out[1], StreamChunk::Reasoning { content } if content == "rs"));
        assert!(matches!(&out[2], StreamChunk::Delta { content } if content == "c"));
    }

    #[test]
    fn tool_progress_merges_only_within_the_same_adjacent_tool() {
        let now = Instant::now();
        let mut buffer = CoalesceBuffer::default();
        for chunk in [
            progress("a", "1"),
            progress("a", "2"),
            progress("b", "3"),
            progress("a", "4"),
        ] {
            buffer.push(chunk, now);
        }
        let out = buffer.flush();
        assert_eq!(out.len(), 3);
        assert!(
            matches!(&out[0], StreamChunk::ToolProgress { tool_call_id, chunk } if tool_call_id == "a" && chunk == "12")
        );
        assert!(
            matches!(&out[1], StreamChunk::ToolProgress { tool_call_id, chunk } if tool_call_id == "b" && chunk == "3")
        );
        assert!(
            matches!(&out[2], StreamChunk::ToolProgress { tool_call_id, chunk } if tool_call_id == "a" && chunk == "4")
        );
    }

    #[test]
    fn immediate_event_is_emitted_after_pending_chunks() {
        let now = Instant::now();
        let mut buffer = CoalesceBuffer::default();
        buffer.push(delta("before"), now);
        let update = buffer.push(
            StreamChunk::Phase {
                phase: "connecting".into(),
            },
            now,
        );
        assert_eq!(update.chunks.len(), 2);
        assert!(matches!(&update.chunks[0], StreamChunk::Delta { content } if content == "before"));
        assert!(matches!(&update.chunks[1], StreamChunk::Phase { phase } if phase == "connecting"));
        assert_eq!(update.flush_at, None);
        assert!(buffer.flush().is_empty());

        let mut buffer = CoalesceBuffer::default();
        buffer.push(delta("pending"), now);
        let update = buffer.push(
            StreamChunk::Subagent {
                event: crate::provider::SubagentEvent {
                    task_id: "a1".into(),
                    parent_id: None,
                    role: "explorer".into(),
                    title: "探索".into(),
                    status: "running".into(),
                    depth: 1,
                    current_action: None,
                    elapsed_ms: 1,
                    receipt: None,
                },
            },
            now,
        );
        assert_eq!(update.chunks.len(), 2);
        assert!(matches!(update.chunks[1], StreamChunk::Subagent { .. }));
    }

    #[test]
    fn done_and_error_flush_pending_chunks_before_terminal() {
        let terminals = [
            StreamChunk::Done {
                finish_reason: None,
                prompt_tokens: None,
                completion_tokens: None,
                total_tokens: None,
                reasoning_tokens: None,
                cached_tokens: None,
                cache_write_tokens: None,
                uncached_input_tokens: None,
                cache_mode: crate::provider::CacheMode::Unknown,
            },
            StreamChunk::Error {
                message: "failed".into(),
            },
        ];
        for terminal in terminals {
            let mut buffer = CoalesceBuffer::default();
            buffer.push(delta("last"), Instant::now());
            let update = buffer.push(terminal, Instant::now());
            assert_eq!(update.chunks.len(), 2);
            assert!(
                matches!(&update.chunks[0], StreamChunk::Delta { content } if content == "last")
            );
            assert!(matches!(
                update.chunks[1],
                StreamChunk::Done { .. } | StreamChunk::Error { .. }
            ));
            assert!(buffer.flush().is_empty());
        }
    }

    #[test]
    fn byte_limit_forces_immediate_flush() {
        let now = Instant::now();
        let mut buffer = CoalesceBuffer::default();
        buffer.push(delta(&"a".repeat(MAX_BUFFER_BYTES / 2)), now);
        let update = buffer.push(delta(&"b".repeat(MAX_BUFFER_BYTES / 2)), now);
        assert_eq!(update.chunks.len(), 1);
        assert!(
            matches!(&update.chunks[0], StreamChunk::Delta { content } if content.len() == MAX_BUFFER_BYTES)
        );
        assert_eq!(update.flush_at, None);
    }

    #[test]
    fn expired_batch_is_flushed_before_new_batch() {
        let start = Instant::now();
        let mut buffer = CoalesceBuffer::default();
        buffer.push(delta("old"), start);
        let update = buffer.push(delta("new"), start + COALESCE_WINDOW);
        assert_eq!(update.chunks.len(), 1);
        assert!(matches!(&update.chunks[0], StreamChunk::Delta { content } if content == "old"));
        assert_eq!(update.flush_at, Some(start + COALESCE_WINDOW * 2));
        let pending = buffer.flush();
        assert!(matches!(&pending[0], StreamChunk::Delta { content } if content == "new"));
    }
}
