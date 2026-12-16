//! W3 本地自动化:定时计划、文件触发、运行历史、失败重试与通知。
//!
//! R-4:任务/工作流相关的新逻辑统一收敛在 `automation`,旧的 `tasks` 领域模块
//! (目标级任务卡)保持不动,IPC 名称不变。调度线程只在总开关打开时工作,
//! 默认关闭;所有执行均在本地完成。

pub mod cron;
pub mod deadline;
pub mod recurrence;
pub mod model;
pub mod run_store;
pub mod runner;
pub mod schedule;
pub mod settings;
pub mod trigger;
pub mod watcher;
pub mod worker;

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use schedule::Decision;

/// 调度器与文件监听共享的运行状态。
pub struct AutomationState {
    pub watchers: watcher::WatchRegistry,
    running: Mutex<HashSet<String>>,
    cancel: Mutex<HashSet<String>>,
}

impl Default for AutomationState {
    fn default() -> Self {
        Self {
            watchers: watcher::WatchRegistry::default(),
            running: Mutex::new(HashSet::new()),
            cancel: Mutex::new(HashSet::new()),
        }
    }
}

impl AutomationState {
    /// 当前运行中的计划数。
    pub fn running_len(&self) -> usize {
        self.running.lock().map(|s| s.len()).unwrap_or(0)
    }
}

/// 状态卡/状态岛用的只读快照。
#[derive(Debug, Clone, Serialize)]
pub struct AutomationStatus {
    pub enabled: bool,
    pub jobs: usize,
    pub running: usize,
    pub watching: usize,
    pub next_run_at: Option<String>,
}

/// 启动调度线程(幂等:只应调用一次)。
pub fn start(app: AppHandle) {
    let spawned = std::thread::Builder::new()
        .name("automation-scheduler".into())
        .spawn(move || {
            loop {
                if let Err(e) = tick(&app) {
                    log::warn!("自动化调度失败: {e}");
                }
                let secs = settings::load(&crate::paths::data_dir())
                    .tick_secs
                    .clamp(5, 300);
                std::thread::sleep(Duration::from_secs(secs));
            }
        });
    if let Err(e) = spawned {
        log::error!("自动化调度线程启动失败: {e}");
    }
}

/// 单次轮询:初始化下次时间、执行到点计划、处理重试队列、同步文件监听。
fn tick(app: &AppHandle) -> Result<(), String> {
    let cfg = settings::load(&crate::paths::data_dir());
    let jobs = {
        let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
        run_store::list_jobs(&conn)?
    };

    if cfg.enabled {
        for job in &jobs {
            let tz = match cron::parse_offset(&job.timezone) {
                Ok(t) => t,
                Err(e) => {
                    log::warn!("计划 {} 时区非法: {e}", job.name);
                    continue;
                }
            };
            let now = chrono::Local::now().with_timezone(&tz);
            let decision = schedule::decide(
                &job.kind,
                job.enabled,
                job.paused,
                &job.schedule,
                &job.timezone,
                job.next_run_at.as_deref(),
                now,
            );
            match decision {
                Ok(Decision::Init(next)) => {
                    let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
                    run_store::set_next_run(&conn, &job.id, Some(&next))?;
                }
                Ok(Decision::Due {
                    trigger,
                    next_run_at,
                    ..
                }) => {
                    {
                        let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
                        run_store::set_next_run(&conn, &job.id, Some(&next_run_at))?;
                    }
                    let _ = spawn_run(app, &job.id, trigger, "", 0);
                }
                Ok(Decision::Skip) => {}
                Err(e) => log::warn!("计划 {} 调度失败: {e}", job.name),
            }
        }

        let now = chrono::Local::now().to_rfc3339();
        let due = {
            let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
            run_store::due_retries(&conn, &now)?
        };
        for run in due {
            let active = jobs
                .iter()
                .any(|j| j.id == run.job_id && j.enabled && !j.paused);
            if !active {
                continue;
            }
            // 只有真正受理了新运行才清除重试标记;计划仍在运行时保留,下个心跳再试
            if spawn_run(app, &run.job_id, "retry", &run.input, run.attempts + 1).is_some() {
                let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
                run_store::clear_retry(&conn, &run.id)?;
            }
        }
    }

    let watching = app
        .state::<AutomationState>()
        .watchers
        .sync(app, &jobs, cfg.enabled)?;

    // P0-2 / B5:任务截止提醒独立于「自动化总开关」,只要 `cfg.deadline_notify` 为 true
    // 就走扫描分支;失败静默,不影响调度主流程。
    let _ = deadline::run_once(app, &cfg);

    // P1-3 / B10:重复任务补生成——同样独立于总开关,只要任务设了 recurrence 就扫描;
    // 错过的周期只补最新 1 个实例(防电脑关机一周后任务列表爆炸)。
    let _ = recurrence::run_once(app);

    log::debug!("自动化心跳:计划 {} 个,监听 {} 个", jobs.len(), watching);
    Ok(())
}

/// 状态岛角标刷新:任务截止提醒发出后让前端把「待办/提醒」计数更新一次。
pub fn island_bump(app: &AppHandle) {
    crate::commands::island::emit_update(app);
}

/// 创建一次运行记录并在后台线程执行;同一计划不允许并发。
pub fn spawn_run(
    app: &AppHandle,
    job_id: &str,
    trigger: &str,
    input: &str,
    attempts: u32,
) -> Option<String> {
    let state = app.state::<AutomationState>();
    {
        let mut running = state.running.lock().ok()?;
        if !running.insert(job_id.to_string()) {
            log::info!("计划 {job_id} 仍在运行,跳过本次触发");
            return None;
        }
    }
    let job = {
        let conn = crate::db::conn().lock().ok()?;
        match run_store::get_job(&conn, job_id) {
            Ok(Some(job)) => job,
            _ => {
                release_running(app, job_id);
                return None;
            }
        }
    };
    let run = {
        let conn = crate::db::conn().lock().ok()?;
        match run_store::start_run(&conn, job_id, trigger, input, attempts) {
            Ok(run) => run,
            Err(e) => {
                log::warn!("运行记录创建失败: {e}");
                release_running(app, job_id);
                return None;
            }
        }
    };
    let run_id = run.id.clone();
    let handle = app.clone();
    let trigger = trigger.to_string();
    let input = input.to_string();
    let spawned = std::thread::Builder::new()
        .name(format!("automation-run-{run_id}"))
        .spawn(move || execute(handle, job, run_id, trigger, input, attempts));
    if let Err(e) = spawned {
        log::error!("自动化运行线程启动失败: {e}");
        release_running(app, job_id);
        return None;
    }
    Some(run.id)
}

fn execute(
    app: AppHandle,
    job: run_store::Job,
    run_id: String,
    trigger: String,
    input: String,
    attempts: u32,
) {
    let started = std::time::Instant::now();
    let cfg = settings::load(&crate::paths::data_dir());
    let tz = cron::parse_offset(&job.timezone).unwrap_or(*chrono::Local::now().offset());
    let now = chrono::Local::now().with_timezone(&tz);
    let files: Vec<String> = input
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    let mut vars = runner::Vars::new(&job.name, now, &files);
    let mut env = worker::RealEnv::new(app.clone(), run_id.clone(), worker::workspace_or_empty());
    let result = runner::run_steps(&job.steps, &mut vars, &mut env);
    let duration = started.elapsed().as_millis() as u64;
    let (status, output, error, retry_at) = match result {
        Ok(out) => ("success".to_string(), out, String::new(), None),
        Err(e) if e.starts_with(runner::CANCELLED) => {
            ("cancelled".to_string(), String::new(), e, None)
        }
        Err(e) => {
            let retry = (cfg.enabled && attempts < job.retry_max).then(|| {
                let delay = schedule::backoff_ms(attempts, job.retry_base_ms) as i64;
                (chrono::Local::now() + chrono::Duration::milliseconds(delay)).to_rfc3339()
            });
            ("failed".to_string(), String::new(), e, retry)
        }
    };
    if let Ok(conn) = crate::db::conn().lock() {
        if let Err(e) = run_store::finish_run(
            &conn,
            &run_id,
            &status,
            &output,
            &error,
            duration,
            retry_at.as_deref(),
        ) {
            log::warn!("运行结果写入失败: {e}");
        }
        let _ = run_store::set_last_run(&conn, &job.id, &chrono::Local::now().to_rfc3339());
        if let Err(e) = run_store::prune_runs(&conn, &job.id, cfg.keep_runs) {
            log::warn!("运行记录清理失败: {e}");
        }
    }
    if cfg.notify && (status == "failed" || (status == "success" && trigger == "catchup")) {
        let body = if status == "failed" {
            format!("{} 执行失败:{}", job.name, error)
        } else {
            format!("{} 已补跑完成", job.name)
        };
        worker::notify_system(&app, "自动化", &body);
    }
    crate::diagnostics::safe_emit(
        &app,
        "automation://run",
        serde_json::json!({
            "run_id": run_id,
            "job_id": job.id,
            "status": status,
            "trigger": trigger,
        }),
    );
    release_running(&app, &job.id);
    if let Some(state) = app.try_state::<AutomationState>()
        && let Ok(mut cancel) = state.cancel.lock()
    {
        cancel.remove(&run_id);
    }
}

fn release_running(app: &AppHandle, job_id: &str) {
    if let Some(state) = app.try_state::<AutomationState>()
        && let Ok(mut running) = state.running.lock()
    {
        running.remove(job_id);
    }
}

/// 请求取消:运行中的节点会在下一步前退出。
pub fn request_cancel(app: &AppHandle, run_id: &str) {
    if let Some(state) = app.try_state::<AutomationState>()
        && let Ok(mut cancel) = state.cancel.lock()
    {
        cancel.insert(run_id.to_string());
    }
}

/// 运行是否已被请求取消。
pub fn is_cancelled(app: &AppHandle, run_id: &str) -> bool {
    app.try_state::<AutomationState>()
        .and_then(|state| state.cancel.lock().ok().map(|c| c.contains(run_id)))
        .unwrap_or(false)
}

/// 只读状态快照。
pub fn status(app: &AppHandle) -> Result<AutomationStatus, String> {
    let cfg = settings::load(&crate::paths::data_dir());
    let jobs = {
        let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
        run_store::list_jobs(&conn)?.len()
    };
    let next_run_at = {
        let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
        run_store::list_jobs(&conn)?
            .iter()
            .filter(|j| j.enabled && !j.paused)
            .filter_map(|j| j.next_run_at.clone())
            .min()
    };
    Ok(AutomationStatus {
        enabled: cfg.enabled,
        jobs,
        running: app
            .try_state::<AutomationState>()
            .map(|s| s.running_len())
            .unwrap_or(0),
        watching: app
            .try_state::<AutomationState>()
            .map(|s| s.watchers.len())
            .unwrap_or(0),
        next_run_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_defaults_are_idle() {
        let st = AutomationState::default();
        assert_eq!(st.running_len(), 0);
        assert_eq!(st.watchers.len(), 0);
    }
}
