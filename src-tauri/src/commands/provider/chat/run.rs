//! 后台对话 run:进程级注册表、带序号的事件广播与状态查询。
//!
//! 生成本身跑在 Tauri 后台任务里,不再持有前端 `Channel`:
//! 每个 chunk 先写入环形缓冲得到单调 `seq`,再以窗口事件 `chat:run` 广播;
//! 结束(正常/报错/取消)时额外广播 `chat:run_end`。
//! 前端因此可以随时挂载/卸载页面,凭 `chat_run_state(run_id, after_seq)` 重放。

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::future::{AbortHandle, Abortable};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::provider::StreamChunk;

#[path = "run/coalesce.rs"]
mod coalesce;
#[path = "run/metrics.rs"]
mod metrics;
#[path = "run/state.rs"]
pub(crate) mod state;
use coalesce::CoalesceBuffer;
use metrics::RunMetrics;
pub use state::chat_run_state;

/// 单个 chunk 事件名:payload `{ run_id, seq, chunk }`。
pub const EVENT_CHUNK: &str = "chat:run";
/// run 终态事件名:payload `{ run_id, status }`。
pub const EVENT_END: &str = "chat:run_end";

/// 单 run 缓冲上限;超出后丢弃最旧 chunk(与 `dropped_through` 一起标记截断)。
const MAX_BUFFERED: usize = 4096;
/// 终态 run 的保留时长(供前端刷新后重放)。
const KEEP_FINISHED: Duration = Duration::from_secs(15 * 60);

/// run 的生命周期状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Running,
    Done,
    Error,
    Cancelled,
}

/// 带序号的流式 chunk(seq 从 1 开始单调递增)。
#[derive(Debug, Clone, Serialize)]
pub struct SeqChunk {
    pub seq: u64,
    pub chunk: StreamChunk,
}

/// 一个后台生成任务的全部可观察状态。
pub struct RunEntry {
    pub id: String,
    pub session_id: Option<String>,
    /// 用户「停止生成」标记:同时供流式收尾与工具执行观察。
    pub cancel: crate::cancel::CancelFlag,
    seq: AtomicU64,
    chunks: Mutex<VecDeque<SeqChunk>>,
    /// 已被丢弃的最旧序号;`after_seq < dropped_through` 表示重放不完整。
    dropped_through: AtomicU64,
    status: Mutex<RunStatus>,
    finished_at: Mutex<Option<Instant>>,
}

// Mutex 中毒一律取回内部值继续用:注册表/缓冲属于观测设施,不能因一次 panic 让后续请求全崩。
fn lock_or_recover<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl RunEntry {
    fn new(id: String, session_id: Option<String>) -> Self {
        Self {
            id,
            session_id,
            cancel: crate::cancel::CancelFlag::new(),
            seq: AtomicU64::new(0),
            chunks: Mutex::new(VecDeque::new()),
            dropped_through: AtomicU64::new(0),
            status: Mutex::new(RunStatus::Running),
            finished_at: Mutex::new(None),
        }
    }

    /// 入缓冲并返回本 chunk 的序号。
    fn push(&self, chunk: StreamChunk) -> u64 {
        let seq = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        let mut buf = lock_or_recover(&self.chunks);
        buf.push_back(SeqChunk { seq, chunk });
        while buf.len() > MAX_BUFFERED {
            if let Some(old) = buf.pop_front() {
                self.dropped_through.store(old.seq, Ordering::SeqCst);
            }
        }
        seq
    }

    fn status(&self) -> RunStatus {
        *lock_or_recover(&self.status)
    }

    fn is_running(&self) -> bool {
        self.status() == RunStatus::Running
    }

    /// 仅在 `Running` 时迁移到终态(幂等,保证 `chat:run_end` 只发一次)。
    fn finish_once(&self, status: RunStatus) -> bool {
        {
            let mut guard = lock_or_recover(&self.status);
            if *guard != RunStatus::Running {
                return false;
            }
            *guard = status;
        }
        *lock_or_recover(&self.finished_at) = Some(Instant::now());
        true
    }

    fn expired(&self, keep: Duration) -> bool {
        match *lock_or_recover(&self.finished_at) {
            Some(at) => at.elapsed() >= keep,
            None => false,
        }
    }

    /// 返回 `after_seq` 之后的 chunk,以及是否因环形缓冲丢弃而截断。
    fn snapshot(&self, after_seq: u64) -> (Vec<SeqChunk>, bool) {
        let buf = lock_or_recover(&self.chunks);
        let dropped = self.dropped_through.load(Ordering::SeqCst);
        (
            buf.iter().filter(|c| c.seq > after_seq).cloned().collect(),
            after_seq < dropped,
        )
    }
}

#[derive(Clone, Serialize)]
struct RunEvent {
    run_id: String,
    seq: u64,
    chunk: StreamChunk,
}

#[derive(Clone, Serialize)]
struct RunEndEvent {
    run_id: String,
    status: RunStatus,
}

/// 流式 chunk 发送端:写缓冲 + 广播事件。可跨任务克隆。
#[derive(Clone)]
pub struct RunSink {
    inner: Arc<SinkShared>,
}

struct SinkShared {
    app: AppHandle,
    entry: Arc<RunEntry>,
    /// 合并、定时器校正、entry.push 与 emit 均在同一临界区，避免克隆/定时器乱序。
    state: Mutex<SinkState>,
    metrics: Mutex<RunMetrics>,
}

#[derive(Default)]
struct SinkState {
    buffer: CoalesceBuffer,
    timer: Option<FlushTimer>,
    generation: u64,
}

struct FlushTimer {
    generation: u64,
    cancel: AbortHandle,
}

impl SinkShared {
    fn emit_chunks(&self, chunks: Vec<StreamChunk>) {
        for chunk in chunks {
            lock_or_recover(&self.metrics).observe(&chunk);
            let seq = self.entry.push(chunk.clone());
            let _ = self.app.emit(
                EVENT_CHUNK,
                RunEvent {
                    run_id: self.entry.id.clone(),
                    seq,
                    chunk,
                },
            );
        }
    }

    fn cancel_timer(state: &mut SinkState) {
        if let Some(timer) = state.timer.take() {
            timer.cancel.abort();
        }
    }

    /// 每个批次至多一个 timer；提前 flush 会 abort，旧任务醒来也会被 generation 拒绝。
    fn schedule_flush(self: &Arc<Self>, state: &mut SinkState, deadline: Instant) {
        state.generation = state.generation.wrapping_add(1);
        let generation = state.generation;
        let (cancel, registration) = AbortHandle::new_pair();
        state.timer = Some(FlushTimer { generation, cancel });
        let weak = Arc::downgrade(self);
        let delay = deadline.saturating_duration_since(Instant::now());
        tauri::async_runtime::spawn(async move {
            if Abortable::new(tokio::time::sleep(delay), registration)
                .await
                .is_err()
            {
                return;
            }
            if let Some(shared) = weak.upgrade() {
                shared.flush_timer(generation);
            }
        });
    }

    fn flush_timer(self: &Arc<Self>, generation: u64) {
        let mut state = lock_or_recover(&self.state);
        if state.timer.as_ref().map(|t| t.generation) != Some(generation) {
            return;
        }
        state.timer.take();
        let chunks = state.buffer.flush_if_due(Instant::now());
        // 极少数提前唤醒时保留原 deadline，不重置 40ms 窗口。
        if let Some(deadline) = state.buffer.deadline() {
            self.schedule_flush(&mut state, deadline);
        }
        self.emit_chunks(chunks);
    }

    fn finish_locked(&self, status: RunStatus) {
        if self.entry.finish_once(status) {
            // 终态事件之前清理，保证收到 Done/Error/Cancelled 后不会被误续跑。
            super::checkpoint::finish(&self.entry.id);
            let _ = self.app.emit(
                EVENT_END,
                RunEndEvent {
                    run_id: self.entry.id.clone(),
                    status,
                },
            );
        }
    }
}

impl RunSink {
    fn new(app: AppHandle, entry: Arc<RunEntry>) -> Self {
        Self {
            inner: Arc::new(SinkShared {
                app,
                metrics: Mutex::new(RunMetrics::new(entry.id.clone())),
                entry,
                state: Mutex::new(SinkState::default()),
            }),
        }
    }

    /// Delta / Reasoning / 同工具 ToolProgress 在 40ms 内合并，其余事件立即发送。
    /// `Done` / `Error` 先 flush，再发送终态 chunk 和 `chat:run_end`。
    pub fn send(&self, chunk: StreamChunk) -> Result<(), String> {
        if matches!(&chunk, StreamChunk::Delta { content } | StreamChunk::Reasoning { content } if !content.is_empty())
        {
            lock_or_recover(&self.inner.metrics).first_token();
        }
        let terminal = match &chunk {
            StreamChunk::Done { .. } => Some(RunStatus::Done),
            StreamChunk::Error { .. } => Some(RunStatus::Error),
            _ => None,
        };
        let mut state = lock_or_recover(&self.inner.state);
        let old_deadline = state.buffer.deadline();
        let update = state.buffer.push(chunk, Instant::now());
        if old_deadline != update.flush_at {
            SinkShared::cancel_timer(&mut state);
        }
        if let Some(deadline) = update.flush_at
            && state.timer.is_none()
        {
            self.inner.schedule_flush(&mut state, deadline);
        }
        self.inner.emit_chunks(update.chunks);
        if let Some(status) = terminal {
            self.inner.finish_locked(status);
        }
        Ok(())
    }

    /// 当前 run id,供子代理任务树归属与整树预算使用。
    pub fn run_id(&self) -> &str {
        &self.inner.entry.id
    }

    /// 供工具执行/调度层观察用户是否已停止生成。
    pub fn cancel_flag(&self) -> crate::cancel::CancelFlag {
        self.inner.entry.cancel.clone()
    }

    /// 本 run 是否已被用户停止生成。
    pub fn is_cancelled(&self) -> bool {
        self.inner.entry.cancel.is_cancelled()
    }

    #[cfg(test)]
    pub(crate) fn snapshot_for_test(&self) -> Vec<StreamChunk> {
        self.inner
            .entry
            .snapshot(0)
            .0
            .into_iter()
            .map(|chunk| chunk.chunk)
            .collect()
    }

    pub fn note_tool_round(&self) {
        lock_or_recover(&self.inner.metrics).tool_round();
    }

    pub fn record_usage(&self, input: u64, output: u64, cost: Option<i64>, estimated: bool) {
        lock_or_recover(&self.inner.metrics).usage(input, output, cost, estimated);
    }

    /// 取消/兜底收口同样先 flush 并取消 timer，保证 `chat:run_end` 是最后事件。
    pub fn finish(&self, status: RunStatus) {
        let mut state = lock_or_recover(&self.inner.state);
        SinkShared::cancel_timer(&mut state);
        let chunks = state.buffer.flush();
        self.inner.emit_chunks(chunks);
        self.inner.finish_locked(status);
        let final_status = self.inner.entry.status();
        lock_or_recover(&self.inner.metrics)
            .finish(self.inner.entry.session_id.as_deref(), final_status);
    }
}

/// 进程级 run 注册表(Tauri State)。
#[derive(Default)]
pub struct ChatRunRegistry {
    runs: Mutex<HashMap<String, Arc<RunEntry>>>,
}

impl ChatRunRegistry {
    fn prune(map: &mut HashMap<String, Arc<RunEntry>>) {
        map.retain(|_, e| !e.expired(KEEP_FINISHED));
    }

    /// 登记一个新 run:run_id 必须唯一,且同一会话不允许并行两个生成。
    pub fn start(
        &self,
        app: AppHandle,
        run_id: String,
        session_id: Option<String>,
    ) -> Result<RunSink, String> {
        let mut map = lock_or_recover(&self.runs);
        Self::prune(&mut map);
        if map.contains_key(&run_id) {
            return Err("run_id 重复,请重试".into());
        }
        if let Some(sid) = session_id.as_deref()
            && map
                .values()
                .any(|e| e.session_id.as_deref() == Some(sid) && e.is_running())
        {
            return Err("该会话已有进行中的生成,请先停止当前生成".into());
        }
        let entry = Arc::new(RunEntry::new(run_id.clone(), session_id));
        map.insert(run_id, entry.clone());
        Ok(RunSink::new(app, entry))
    }

    /// 标记某个 run 为已取消(前端停止生成时调用);返回是否命中。
    pub fn cancel(&self, run_id: &str) -> bool {
        match self.get(run_id) {
            Some(entry) => {
                entry.cancel.cancel();
                true
            }
            None => false,
        }
    }

    fn get(&self, run_id: &str) -> Option<Arc<RunEntry>> {
        let mut map = lock_or_recover(&self.runs);
        Self::prune(&mut map);
        map.get(run_id).cloned()
    }
}

#[cfg(test)]
#[path = "run/tests.rs"]
mod tests;
