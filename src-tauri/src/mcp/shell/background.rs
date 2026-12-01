//! shell 后台任务:进程级注册表、原始输出日志、增量轮询与主动停止。

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use tokio::process::Child;
use tokio::task::JoinHandle;

use super::kill::kill_tree;
use super::stream_reader::{OutputTee, drain_with_timeout};
use super::support::decode_output;

/// 终态任务保留 30 分钟,供模型按 cursor 读完尾部输出。
const TERMINAL_RETENTION: Duration = Duration::from_secs(30 * 60);
const DEFAULT_MAX_CHARS: usize = 12_000;
const MAX_CHARS: usize = 100_000;
/// 单页最多读取 256KiB 原始字节;达到上限时由 has_more 指示继续翻页。
const MAX_READ_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TaskStatus {
    Running,
    Exited(Option<i32>),
    Stopped,
}

impl TaskStatus {
    pub(crate) fn label(self) -> String {
        match self {
            Self::Running => "running".into(),
            Self::Exited(code) => format!(
                "exited(exit_code={})",
                code.map(|c| c.to_string()).unwrap_or_else(|| "?".into())
            ),
            Self::Stopped => "stopped".into(),
        }
    }
}

#[derive(Clone)]
struct TaskRecord {
    pid: u32,
    command: String,
    started: Instant,
    started_at: SystemTime,
    status: TaskStatus,
    finished_at: Option<Instant>,
    output_path: PathBuf,
}

#[derive(Default)]
struct Registry {
    tasks: HashMap<String, TaskRecord>,
}

impl Registry {
    fn finish(&mut self, task_id: &str, status: TaskStatus) {
        if let Some(task) = self.tasks.get_mut(task_id) {
            // task_stop 已收口为 stopped,迟到的 wait 结果不得覆盖停止语义。
            if task.status == TaskStatus::Running {
                task.status = status;
                task.finished_at = Some(Instant::now());
            }
        }
    }

    fn cleanup_expired(&mut self, now: Instant, retention: Duration) {
        let expired: Vec<String> = self
            .tasks
            .iter()
            .filter(|(_, task)| {
                task.finished_at
                    .is_some_and(|at| now.saturating_duration_since(at) >= retention)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in expired {
            if let Some(task) = self.tasks.remove(&id) {
                let _ = std::fs::remove_file(task.output_path);
            }
        }
    }
}

fn registry() -> &'static Mutex<Registry> {
    static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(Registry::default()))
}

fn cleanup_expired() {
    registry()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .cleanup_expired(Instant::now(), TERMINAL_RETENTION);
}

/// 从前台启动阶段就存在的日志;只有真正转后台时才进入注册表。
pub(crate) struct PendingOutput {
    task_id: String,
    output_path: PathBuf,
    tee: OutputTee,
}

impl PendingOutput {
    pub(crate) fn create(data_dir: &Path) -> Result<Self, String> {
        cleanup_expired();
        let dir = data_dir.join("tmp").join("tasks");
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("创建后台任务日志目录失败 `{}`: {e}", dir.display()))?;
        let task_id = format!("shell-{}", uuid::Uuid::new_v4());
        let output_path = dir.join(format!("{task_id}.log"));
        let tee = OutputTee::create(&output_path)
            .map_err(|e| format!("创建后台任务日志失败 `{}`: {e}", output_path.display()))?;
        Ok(Self {
            task_id,
            output_path,
            tee,
        })
    }

    pub(crate) fn tee(&self) -> OutputTee {
        self.tee.clone()
    }

    /// 前台未转后台时关闭并删除临时日志;转后台路径不得调用。
    pub(crate) fn discard(self) {
        self.tee.close();
        let _ = std::fs::remove_file(&self.output_path);
    }
}

pub(crate) struct BackgroundInfo {
    pub(crate) task_id: String,
    pub(crate) output_path: PathBuf,
    pub(crate) cursor: u64,
}

/// 把仍运行的 Child 和两条采集任务整体移交后台监视器,调用方不再等待或杀进程。
pub(crate) fn attach(
    pending: PendingOutput,
    mut child: Child,
    stdout: JoinHandle<Vec<u8>>,
    stderr: JoinHandle<Vec<u8>>,
    pid: u32,
    command: String,
    started: Instant,
) -> BackgroundInfo {
    cleanup_expired();
    let cursor = pending.tee.len();
    let task_id = pending.task_id.clone();
    let output_path = pending.output_path.clone();
    let record = TaskRecord {
        pid,
        command,
        started,
        started_at: SystemTime::now()
            .checked_sub(started.elapsed())
            .unwrap_or_else(SystemTime::now),
        status: TaskStatus::Running,
        finished_at: None,
        output_path: output_path.clone(),
    };
    registry()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .tasks
        .insert(task_id.clone(), record);

    let monitor_id = task_id.clone();
    let tee = pending.tee.clone();
    tokio::spawn(async move {
        let waited = child.wait().await;
        // 主进程退出后仍按前台相同策略限时收尾管道,避免残留子进程让监视器挂死。
        let _ = drain_with_timeout(stdout).await;
        let _ = drain_with_timeout(stderr).await;
        tee.close();
        let status = match waited {
            Ok(status) => TaskStatus::Exited(status.code()),
            Err(_) => TaskStatus::Exited(None),
        };
        registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .finish(&monitor_id, status);
    });
    BackgroundInfo {
        task_id,
        output_path,
        cursor,
    }
}

pub(crate) struct TaskOutput {
    pub(crate) task_id: String,
    pub(crate) pid: u32,
    pub(crate) command: String,
    pub(crate) started_at: SystemTime,
    pub(crate) elapsed: Duration,
    pub(crate) status: TaskStatus,
    pub(crate) output_path: PathBuf,
    pub(crate) content: String,
    pub(crate) next_cursor: u64,
    pub(crate) has_more: bool,
}

pub(crate) struct TaskStopped {
    pub(crate) task_id: String,
    pub(crate) pid: u32,
    pub(crate) status: TaskStatus,
    pub(crate) output_path: PathBuf,
    pub(crate) was_running: bool,
}

fn unknown_task(task_id: &str) -> String {
    format!("后台任务 `{task_id}` 不存在或已过期;请核对 task_id,过期任务的输出日志已清理")
}

/// 按字节 cursor 增量读取日志;单页字符数与原始字节数均有上限。
pub(crate) fn output(
    task_id: &str,
    cursor: u64,
    max_chars: Option<usize>,
) -> Result<TaskOutput, String> {
    cleanup_expired();
    let task = registry()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .tasks
        .get(task_id)
        .cloned()
        .ok_or_else(|| unknown_task(task_id))?;
    let max_chars = max_chars.unwrap_or(DEFAULT_MAX_CHARS).clamp(1, MAX_CHARS);
    let (content, next_cursor, has_more) = read_page(&task.output_path, cursor, max_chars)?;
    Ok(TaskOutput {
        task_id: task_id.to_string(),
        pid: task.pid,
        command: task.command,
        started_at: task.started_at,
        elapsed: task.started.elapsed(),
        status: task.status,
        output_path: task.output_path,
        content,
        next_cursor,
        has_more,
    })
}

fn read_page(path: &Path, cursor: u64, max_chars: usize) -> Result<(String, u64, bool), String> {
    let mut file = std::fs::File::open(path)
        .map_err(|e| format!("读取后台任务日志失败 `{}`: {e}", path.display()))?;
    let file_len = file.metadata().map_err(|e| e.to_string())?.len();
    if cursor > file_len {
        return Err(format!(
            "cursor {cursor} 超出当前日志长度 {file_len};请使用上一次返回的 next_cursor"
        ));
    }
    file.seek(SeekFrom::Start(cursor))
        .map_err(|e| format!("定位后台任务日志失败: {e}"))?;
    let byte_limit = max_chars.saturating_mul(4).clamp(4, MAX_READ_BYTES);
    let mut bytes = Vec::new();
    file.take(byte_limit as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("读取后台任务日志失败: {e}"))?;
    let at_eof = cursor + bytes.len() as u64 >= file_len;
    let (content, consumed) = decode_page(bytes, max_chars, at_eof);
    let next_cursor = cursor + consumed as u64;
    Ok((content, next_cursor, next_cursor < file_len))
}

/// 避免在 UTF-8/GBK 多字节字符中间推进 cursor;截断正文时同步换算原始字节消耗量。
fn decode_page(mut bytes: Vec<u8>, max_chars: usize, at_eof: bool) -> (String, usize) {
    let utf8 = match std::str::from_utf8(&bytes) {
        Ok(_) => true,
        Err(e) if !at_eof && e.error_len().is_none() => {
            bytes.truncate(e.valid_up_to());
            true
        }
        Err(_) => false,
    };
    if utf8 {
        let mut text = decode_output(&bytes);
        let consumed = match text.char_indices().nth(max_chars) {
            Some((at, _)) => {
                text.truncate(at);
                at
            }
            None => bytes.len(),
        };
        return (text, consumed);
    }
    // GBK 首字节落在页尾时留给下一页,否则解码会产生一个虚假的替换字符。
    if !at_eof && has_trailing_gbk_lead(&bytes) {
        bytes.pop();
    }
    let text = decode_output(&bytes);
    if text.chars().count() <= max_chars {
        return (text, bytes.len());
    }
    let prefix: String = text.chars().take(max_chars).collect();
    let consumed = {
        let (encoded, _, _) = encoding_rs::GBK.encode(&prefix);
        encoded.len().min(bytes.len())
    };
    (prefix, consumed)
}

/// 按 GBK 双字节序列扫描,只有真正未配对的页尾首字节才延期消费。
fn has_trailing_gbk_lead(bytes: &[u8]) -> bool {
    let mut i = 0;
    while i < bytes.len() {
        if (0x81..=0xfe).contains(&bytes[i]) {
            if i + 1 == bytes.len() {
                return true;
            }
            let trail = bytes[i + 1];
            i += if (0x40..=0xfe).contains(&trail) && trail != 0x7f {
                2
            } else {
                1
            };
        } else {
            i += 1;
        }
    }
    false
}

pub(crate) async fn stop(task_id: &str) -> Result<TaskStopped, String> {
    cleanup_expired();
    let (task, was_running) = {
        let mut registry = registry().lock().unwrap_or_else(|e| e.into_inner());
        let task = registry
            .tasks
            .get_mut(task_id)
            .ok_or_else(|| unknown_task(task_id))?;
        let was_running = task.status == TaskStatus::Running;
        if was_running {
            task.status = TaskStatus::Stopped;
            task.finished_at = Some(Instant::now());
        }
        (task.clone(), was_running)
    };
    if was_running {
        kill_tree(task.pid).await;
    }
    Ok(TaskStopped {
        task_id: task_id.to_string(),
        pid: task.pid,
        status: task.status,
        output_path: task.output_path,
        was_running,
    })
}

#[cfg(test)]
mod tests;
