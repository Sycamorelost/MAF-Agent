//! 文件触发监听(D-08):工作区内目录 + glob 忽略 + 防抖 + 批量合并。
//!
//! 每个文件计划一个 notify watcher;关闭总开关或暂停计划时立即释放监听。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{RecvTimeoutError, SyncSender, sync_channel};
use std::time::Duration;

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tauri::AppHandle;

use super::run_store::Job;
use super::trigger::{Batch, ChangeKind, should_process};

struct Watched {
    key: String,
    /// 仅为保活:drop 时自动停止监听。
    _watcher: RecommendedWatcher,
}

/// 文件监听表:计划 id → watcher。
#[derive(Default)]
pub struct WatchRegistry {
    map: Mutex<HashMap<String, Watched>>,
}

fn config_key(job: &Job) -> String {
    format!(
        "{}|{}|{}|{}|{}",
        job.watch_dir, job.include_glob, job.ignore_glob, job.debounce_ms, job.updated
    )
}

impl WatchRegistry {
    /// 同步监听集合:启用时按计划创建/重建,关闭时全部释放。
    pub fn sync(&self, app: &AppHandle, jobs: &[Job], enabled: bool) -> Result<usize, String> {
        let mut map = self.map.lock().map_err(|e| e.to_string())?;
        let desired: Vec<&Job> = if enabled {
            jobs.iter()
                .filter(|j| {
                    j.kind == "file" && j.enabled && !j.paused && !j.watch_dir.trim().is_empty()
                })
                .collect()
        } else {
            Vec::new()
        };
        map.retain(|id, _| desired.iter().any(|j| &j.id == id));
        for job in desired {
            let key = config_key(job);
            if map.get(&job.id).map(|w| w.key == key).unwrap_or(false) {
                continue;
            }
            map.remove(&job.id);
            match build(app, job) {
                Ok(watcher) => {
                    map.insert(
                        job.id.clone(),
                        Watched {
                            key,
                            _watcher: watcher,
                        },
                    );
                }
                Err(e) => log::warn!("文件监听启动失败({}): {e}", job.name),
            }
        }
        Ok(map.len())
    }

    /// 当前监听数量。
    pub fn len(&self) -> usize {
        self.map.lock().map(|m| m.len()).unwrap_or(0)
    }
}

fn build(app: &AppHandle, job: &Job) -> Result<RecommendedWatcher, String> {
    let root = PathBuf::from(job.watch_dir.trim());
    if !root.is_dir() {
        return Err(format!("目录不存在:{}", root.display()));
    }
    let (tx, rx): (SyncSender<Event>, _) = sync_channel(256);
    let mut watcher = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
        if let Ok(ev) = res {
            // 通道满说明消费线程落后,直接丢弃避免阻塞系统回调
            let _ = tx.try_send(ev);
        }
    })
    .map_err(|e| format!("创建 watcher 失败: {e}"))?;
    watcher
        .watch(&root, RecursiveMode::Recursive)
        .map_err(|e| format!("监听 {} 失败: {e}", root.display()))?;

    let app = app.clone();
    let include = job.include_glob.clone();
    let ignore = job.ignore_glob.clone();
    let debounce = job.debounce_ms;
    let job_id = job.id.clone();
    let name = job.name.clone();
    std::thread::Builder::new()
        .name(format!("automation-watch-{job_id}"))
        .spawn(move || {
            let mut batch = Batch::default();
            loop {
                match rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(ev) => {
                        let Some(kind) = kind_of(&ev.kind) else {
                            continue;
                        };
                        let now_ms = chrono::Local::now().timestamp_millis();
                        for p in ev.paths {
                            if let Some(rel) = should_process(&root, &p, &include, &ignore, &[]) {
                                batch.push(rel, kind, now_ms);
                            }
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                let ready = batch.take_ready(chrono::Local::now().timestamp_millis(), debounce);
                if ready.is_empty() {
                    continue;
                }
                let input: Vec<String> = ready
                    .iter()
                    .map(|c| format!("{} {}", kind_label(c.kind), c.path))
                    .collect();
                log::info!("文件触发 {}:合并 {} 个变化", name, input.len());
                let _ = super::spawn_run(&app, &job_id, "file", &input.join("\n"), 0);
            }
        })
        .map_err(|e| format!("启动监听线程失败: {e}"))?;
    Ok(watcher)
}

fn kind_of(kind: &EventKind) -> Option<ChangeKind> {
    match kind {
        EventKind::Create(_) => Some(ChangeKind::Created),
        EventKind::Modify(_) => Some(ChangeKind::Modified),
        EventKind::Remove(_) => Some(ChangeKind::Removed),
        _ => None,
    }
}

fn kind_label(kind: ChangeKind) -> &'static str {
    match kind {
        ChangeKind::Created => "新增",
        ChangeKind::Modified => "修改",
        ChangeKind::Removed => "删除",
    }
}
