//! PTY 会话注册表 —— 持有所有活动 PTY 进程 + 输出缓冲 + seq。
//!
//! 安全模型(§7.1):
//! - 用户终端:PTY 中真实交互 shell,所有 stdin 直接来自用户键盘
//! - Agent shell_exec:继续走现有工具审批内核,不走这里
//! - Agent 任何工具都不能调用 terminal_input IPC(命令权限 gate)

use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};
use std::time::{SystemTime, UNIX_EPOCH};

use portable_pty::MasterPty;
use serde::Serialize;

mod shells;
pub use shells::*;

/// 每终端输出回放上限(字节)。超出后丢弃最旧的块,保留最近上下文。
const OUTPUT_LOG_CAP_BYTES: usize = 256 * 1024;

/// 终端会话(元数据)。
pub struct TerminalSession {
    pub id: String,
    pub session_id: Option<String>,
    pub cwd: String,
    pub shell: String,
    pub seq: AtomicU64,
    pub started_at_ms: i64,
    pub exit_code: Mutex<Option<i32>>,
    /// 有界输出日志(seq 单调),供面板重新挂载时回放
    log: Mutex<(VecDeque<TerminalOutputEvent>, usize)>,
}

impl TerminalSession {
    pub fn new(id: String, session_id: Option<String>, cwd: String, shell: String) -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        Self {
            id,
            session_id,
            cwd,
            shell,
            seq: AtomicU64::new(0),
            started_at_ms: now,
            exit_code: Mutex::new(None),
            log: Mutex::new((VecDeque::new(), 0)),
        }
    }

    /// 记录一块输出并按字节上限裁剪最旧内容。
    ///
    /// 极端情况:单块本身就超过上限(例如一次 `cat` 出一个大文件)。
    /// 不能把整块丢掉(会让回放完全空白),而是截取该块的尾部保留。
    pub fn push_output(&self, mut event: TerminalOutputEvent) {
        let mut guard = self.log.lock().unwrap();
        let (log, bytes) = &mut *guard;

        if event.data.len() > OUTPUT_LOG_CAP_BYTES {
            // 只保留最后 CAP 字节;按 UTF-8 字符边界回退,避免切坏多字节字符
            let mut cut = event.data.len() - OUTPUT_LOG_CAP_BYTES;
            while cut < event.data.len() && !event.data.is_char_boundary(cut) {
                cut += 1;
            }
            event.data = event.data[cut..].to_string();
            log.clear();
            *bytes = 0;
        }

        *bytes += event.data.len();
        log.push_back(event);
        while *bytes > OUTPUT_LOG_CAP_BYTES {
            match log.pop_front() {
                Some(old) => *bytes = bytes.saturating_sub(old.data.len()),
                None => break,
            }
        }
    }

    /// 取 `after_seq` 之后的输出(最多 limit 块)。
    pub fn replay(&self, after_seq: u64, limit: usize) -> Vec<TerminalOutputEvent> {
        let guard = self.log.lock().unwrap();
        guard
            .0
            .iter()
            .filter(|e| e.seq > after_seq)
            .take(limit.max(1))
            .cloned()
            .collect()
    }

    /// 记录退出码。用户输入 `exit` 或 shell 崩溃时由监视线程回填,
    /// 否则切回项目时 `terminal_list` 会把已结束的终端报成"仍在运行"。
    pub fn mark_exited(&self, code: Option<i32>) {
        if let Ok(mut g) = self.exit_code.lock() {
            *g = code;
        }
    }
}

/// 进程注册表(线程安全,存 Arc<TerminalSession>)。
pub struct TerminalRegistry {
    sessions: Mutex<HashMap<String, Arc<TerminalSession>>>,
}

impl TerminalRegistry {
    pub fn new() -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
        }
    }
    pub fn insert(&self, s: Arc<TerminalSession>) {
        self.sessions.lock().unwrap().insert(s.id.clone(), s);
    }
    pub fn get(&self, id: &str) -> Option<Arc<TerminalSession>> {
        self.sessions.lock().unwrap().get(id).cloned()
    }
    pub fn remove(&self, id: &str) {
        self.sessions.lock().unwrap().remove(id);
    }
    pub fn next_seq(&self, id: &str) -> u64 {
        self.sessions
            .lock()
            .unwrap()
            .get(id)
            .map(|s| s.seq.fetch_add(1, Ordering::Relaxed) + 1)
            .unwrap_or(0)
    }
    pub fn list(&self) -> Vec<TerminalSummary> {
        self.sessions
            .lock()
            .unwrap()
            .values()
            .map(|s| TerminalSummary {
                id: s.id.clone(),
                session_id: s.session_id.clone(),
                cwd: s.cwd.clone(),
                shell: s.shell.clone(),
                started_at_ms: s.started_at_ms,
                exit_code: *s.exit_code.lock().unwrap(),
            })
            .collect()
    }
}

impl Default for TerminalRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TerminalSummary {
    pub id: String,
    pub session_id: Option<String>,
    pub cwd: String,
    pub shell: String,
    pub started_at_ms: i64,
    pub exit_code: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TerminalOutputEvent {
    pub terminal_id: String,
    pub seq: u64,
    pub data: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TerminalExitEvent {
    pub terminal_id: String,
    pub exit_code: Option<i32>,
}

// ============ PTY Handle(Command 层使用) ============

/// PTY 句柄 —— 持有 MasterPty + Write + Child + 后台 reader 线程。
pub struct TerminalHandle {
    /// shell 的 OS pid;停止时必须先终止整棵树,仅关闭 ConPTY 会留下后代进程。
    pub child_pid: Option<u32>,
    /// Option 便于按确定顺序关闭:先关 writer(EOF),再关 master(释放 ConPTY),
    /// 最后才能安全 join reader。顺序错了 reader 会永久阻塞,把 UI 线程卡死。
    pub master: Option<Box<dyn MasterPty + Send>>,
    pub writer: Option<Box<dyn Write + Send>>,
    pub reader_handle: Option<std::thread::JoinHandle<()>>,
}

impl TerminalHandle {
    /// 关 writer(给子进程 EOF)→ 关 master(让阻塞中的 read 返回)。
    /// 必须在 join reader 之前调用。
    pub fn shutdown(&mut self) {
        self.writer = None;
        self.master = None;
    }

    /// 有界等待 reader 退出:主线程绝不允许无限期阻塞。
    /// 返回 true 表示线程已在超时内结束。
    pub fn join_reader(&mut self, timeout: std::time::Duration) -> bool {
        let Some(handle) = self.reader_handle.take() else {
            return true;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = handle.join();
            let _ = tx.send(());
        });
        rx.recv_timeout(timeout).is_ok()
    }
}

// ============ 全局注册表 ============

pub static TERMINAL_REGISTRY: std::sync::LazyLock<TerminalRegistry> =
    std::sync::LazyLock::new(TerminalRegistry::new);

pub static PTY_HANDLES: std::sync::LazyLock<Mutex<HashMap<String, TerminalHandle>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

#[cfg(test)]
mod tests;
