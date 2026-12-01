//! 管道增量读取:边读边回调(节流合并),同时聚合完整字节供精确解码。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::AsyncReadExt;
use tokio::time::Instant;

use super::ProgressFn;

/// 单条管道完整采集上限(8MiB):超出后继续排空但不再追加,避免无限输出吃内存;
/// 进程若被卡住仍由执行超时兜底。
pub(crate) const CAPTURE_CAP: usize = 8 * 1024 * 1024;
/// 进度合并阈值:累计到 2KB 立即回调一次。
const FLUSH_BYTES: usize = 2048;
/// 进度合并节流:距上次回调 ≥100ms 即回调(保证慢速逐行输出也能及时显示)。
const FLUSH_INTERVAL: Duration = Duration::from_millis(100);
/// 单条管道的进度事件上限,超出后静默跳过(仍继续读取/聚合)。
const MAX_EVENTS: usize = 10_000;

/// 原始输出 tee:stdout/stderr 每读到一段就写同一文件,不受内存聚合上限影响。
/// Option<File> 用于前台结束后先关闭句柄再删除(Windows 不能删除打开中的文件)。
#[derive(Clone)]
pub(crate) struct OutputTee {
    file: Arc<Mutex<Option<std::fs::File>>>,
    written: Arc<AtomicU64>,
}

impl OutputTee {
    pub(crate) fn create(path: &Path) -> std::io::Result<Self> {
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        Ok(Self {
            file: Arc::new(Mutex::new(Some(file))),
            written: Arc::new(AtomicU64::new(0)),
        })
    }

    pub(crate) fn len(&self) -> u64 {
        self.written.load(Ordering::Relaxed)
    }

    pub(crate) fn close(&self) {
        self.file.lock().unwrap_or_else(|e| e.into_inner()).take();
    }

    fn append(&self, data: &[u8]) {
        let mut guard = self.file.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(file) = guard.as_mut()
            && file.write_all(data).is_ok()
        {
            self.written.fetch_add(data.len() as u64, Ordering::Relaxed);
        }
    }
}

/// 在独立任务里增量读取一个管道:边读边按 `progress` 回调展示文本并 tee 原始字节,
/// 任务结束时返回完整(受 `CAPTURE_CAP` 限制的)原始字节。
/// `_tag` 仅用于区分 stdout/stderr(调试阅读;不影响回调内容)。
pub(crate) fn spawn_capture<R>(
    pipe: Option<R>,
    progress: Option<ProgressFn>,
    _tag: &'static str,
    tee: Option<OutputTee>,
) -> tokio::task::JoinHandle<Vec<u8>>
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut captured: Vec<u8> = Vec::new();
        let mut pending: Vec<u8> = Vec::new();
        let mut events = 0usize;
        let mut last_flush = Instant::now();
        let Some(mut reader) = pipe else {
            return captured;
        };
        let mut buf = [0u8; 8192];
        loop {
            let deadline = last_flush + FLUSH_INTERVAL;
            tokio::select! {
                r = reader.read(&mut buf) => match r {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let data = &buf[..n];
                        if let Some(tee) = &tee {
                            tee.append(data);
                        }
                        if captured.len() < CAPTURE_CAP {
                            let remain = CAPTURE_CAP - captured.len();
                            captured.extend_from_slice(&data[..data.len().min(remain)]);
                        }
                        pending.extend_from_slice(data);
                        if pending.len() >= FLUSH_BYTES {
                            flush(&mut pending, &progress, &mut events);
                            last_flush = Instant::now();
                        }
                    }
                },
                _ = tokio::time::sleep_until(deadline) => {
                    if !pending.is_empty() {
                        flush(&mut pending, &progress, &mut events);
                    }
                    last_flush = Instant::now();
                }
            }
        }
        // EOF 前最后一次 flush:尾部不足阈值的零散输出也要展示
        if !pending.is_empty() {
            flush(&mut pending, &progress, &mut events);
        }
        captured
    })
}

/// 回调一次进度:展示用 `from_utf8_lossy`(允许替换字符);事件数超限后静默跳过。
fn flush(pending: &mut Vec<u8>, progress: &Option<ProgressFn>, events: &mut usize) {
    if pending.is_empty() {
        return;
    }
    if let Some(cb) = progress
        && *events < MAX_EVENTS
    {
        let text = String::from_utf8_lossy(pending);
        cb(&text);
        *events += 1;
    }
    pending.clear();
}

/// 限时收尾已退出的命令管道:最多再等 2 秒,超时直接丢弃(不阻塞工具返回)。
pub(crate) async fn drain_with_timeout(mut task: tokio::task::JoinHandle<Vec<u8>>) -> Vec<u8> {
    match tokio::time::timeout(Duration::from_secs(2), &mut task).await {
        Ok(Ok(buf)) => buf,
        _ => {
            task.abort();
            Vec::new()
        }
    }
}

/// P9:把完整命令输出写到 `data/tmp/cmd/<时间>-<随机>.log`,返回落盘路径。
/// 同一目录下超过 24 小时的旧日志在写入时顺手清理,避免无限堆积。
pub(crate) fn save_full_output(dir: &Path, text: &str) -> Option<PathBuf> {
    let sub = dir.join("tmp").join("cmd");
    std::fs::create_dir_all(&sub).ok()?;
    cleanup_cmd_logs(&sub);
    let name = format!(
        "{}-{}.log",
        chrono::Local::now().format("%Y%m%d-%H%M%S"),
        &uuid::Uuid::new_v4().to_string()[..8]
    );
    let path = sub.join(name);
    std::fs::write(&path, text).ok()?;
    Some(path)
}

fn cleanup_cmd_logs(sub: &Path) {
    let Ok(read) = std::fs::read_dir(sub) else {
        return;
    };
    let cutoff = std::time::SystemTime::now() - Duration::from_secs(24 * 3600);
    for entry in read.flatten() {
        let path = entry.path();
        if path.extension().and_then(|x| x.to_str()) != Some("log") {
            continue;
        }
        let expired = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .map(|t| t < cutoff)
            .unwrap_or(false);
        if expired {
            let _ = std::fs::remove_file(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use tokio::io::AsyncWriteExt;

    use super::*;

    /// 中途可见:第一段输出必须在任务结束前回调到前端(而不是等 EOF 才一次性给出)。
    #[tokio::test]
    async fn progress_visible_before_eof() {
        let (mut writer, reader) = tokio::io::duplex(1024);
        let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let first_cb_at: Arc<Mutex<Option<Instant>>> = Arc::new(Mutex::new(None));
        let seen_cb = seen.clone();
        let first_cb = first_cb_at.clone();
        let progress: ProgressFn = Arc::new(move |s: &str| {
            let mut at = first_cb.lock().unwrap();
            if at.is_none() {
                *at = Some(Instant::now());
            }
            drop(at);
            seen_cb.lock().unwrap().push(s.to_string());
        });

        let task = spawn_capture(Some(reader), Some(progress), "stdout", None);
        writer.write_all(b"hello").await.unwrap();
        writer.flush().await.unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        let write_world_at = Instant::now();
        writer.write_all(b"world").await.unwrap();
        writer.flush().await.unwrap();
        drop(writer);

        let bytes = tokio::time::timeout(Duration::from_secs(5), task)
            .await
            .expect("读取任务应在限时内结束")
            .expect("读取任务不应 panic");
        assert_eq!(bytes, b"helloworld");

        let first = (*first_cb_at.lock().unwrap()).expect("至少应有一次进度回调");
        assert!(
            first < write_world_at,
            "第一段输出必须在写入第二段之前就回调,实际晚于(或未回调)"
        );
        let texts = seen.lock().unwrap().join("");
        assert!(texts.contains("hello"), "回调内容缺 hello:{texts}");
    }

    /// 超限截断:完整采集不超过 CAPTURE_CAP,多余字节仍被读走(排空)但不追加。
    #[tokio::test]
    async fn capture_is_capped() {
        let (mut writer, reader) = tokio::io::duplex(64 * 1024);
        let progress: ProgressFn = Arc::new(|_: &str| {});
        let task = spawn_capture(Some(reader), Some(progress), "stdout", None);
        let chunk = vec![b'x'; 64 * 1024];
        let writer_task = tokio::spawn(async move {
            let mut written = 0usize;
            let total = CAPTURE_CAP + 1024 * 1024;
            while written < total {
                if writer.write_all(&chunk).await.is_err() {
                    break;
                }
                written += chunk.len();
            }
            drop(writer);
        });

        let bytes = tokio::time::timeout(Duration::from_secs(20), task)
            .await
            .expect("读取任务应在限时内结束")
            .expect("读取任务不应 panic");
        let _ = tokio::time::timeout(Duration::from_secs(5), writer_task).await;
        assert_eq!(bytes.len(), CAPTURE_CAP, "采集长度必须截断到上限");
    }
}
