//! W3 本地自动化 IPC:计划增删改、手动运行、运行历史、取消/重试与设置。

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::automation::{self, cron, run_store, schedule, settings};
use crate::db;

fn with_conn<T>(f: impl FnOnce(&rusqlite::Connection) -> Result<T, String>) -> Result<T, String> {
    let conn = db::conn()
        .lock()
        .map_err(|e| format!("db lock 失败: {e}"))?;
    f(&conn)
}

fn default_true() -> bool {
    true
}

fn default_debounce() -> u64 {
    1_500
}

fn default_retry_max() -> u32 {
    2
}

fn default_retry_base() -> u64 {
    30_000
}

/// 计划保存输入;缺省字段使用安全默认。
#[derive(Debug, Deserialize)]
pub struct JobInput {
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub schedule: String,
    #[serde(default)]
    pub timezone: String,
    #[serde(default)]
    pub watch_dir: String,
    #[serde(default)]
    pub include_glob: String,
    #[serde(default)]
    pub ignore_glob: String,
    #[serde(default = "default_debounce")]
    pub debounce_ms: u64,
    pub steps: String,
    #[serde(default = "default_retry_max")]
    pub retry_max: u32,
    #[serde(default = "default_retry_base")]
    pub retry_base_ms: u64,
}

fn validate_steps(steps: &str, workspace: &std::path::Path) -> Result<(), String> {
    let v: serde_json::Value =
        serde_json::from_str(steps).map_err(|e| format!("步骤 JSON 非法: {e}"))?;
    let arr = v
        .get("steps")
        .and_then(|s| s.as_array())
        .ok_or_else(|| "步骤 JSON 缺少 steps 数组".to_string())?;
    if arr.is_empty() {
        return Err("至少需要一个节点".into());
    }
    for (i, step) in arr.iter().enumerate() {
        let kind = step
            .get("type")
            .and_then(|s| s.as_str())
            .ok_or_else(|| format!("第 {} 个节点缺少 type", i + 1))?;
        match kind {
            "scan_dir" => {
                let dir = step.get("dir").and_then(|s| s.as_str()).unwrap_or("");
                if dir.trim().is_empty() {
                    return Err(format!("第 {} 个节点缺少 dir", i + 1));
                }
                let p = std::path::Path::new(dir.trim());
                if !p.is_absolute() {
                    return Err(format!("第 {} 个节点 dir 必须是绝对路径", i + 1));
                }
                let ok = crate::automation::trigger::relative_under(workspace, p).is_some()
                    || p == workspace;
                if !ok {
                    return Err(format!("第 {} 个节点 dir 必须在工作区内", i + 1));
                }
            }
            "append_note" => {
                let title = step.get("title").and_then(|s| s.as_str()).unwrap_or("");
                if title.trim().is_empty() {
                    return Err(format!("第 {} 个节点缺少 title", i + 1));
                }
            }
            "notify" | "model" => {}
            other => return Err(format!("第 {} 个节点类型未知:{other}", i + 1)),
        }
    }
    Ok(())
}

fn workspace_root() -> Result<std::path::PathBuf, String> {
    crate::fs::paths::default_workspace_root()
}

/// 新建或更新计划;非法 cron/时区/路径/步骤直接拒绝。
#[tauri::command]
pub async fn automation_job_save(input: JobInput) -> Result<run_store::Job, String> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err("计划名称不能为空".into());
    }
    let kind = input.kind.as_deref().unwrap_or("schedule");
    if kind != "schedule" && kind != "file" {
        return Err("计划类型只能是 schedule / file".into());
    }
    let workspace = workspace_root()?;
    validate_steps(&input.steps, &workspace)?;

    let existing = match input.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(id) => with_conn(|conn| run_store::get_job(conn, id))?,
        None => None,
    };
    let now = chrono::Local::now().to_rfc3339();
    let id = existing
        .as_ref()
        .map(|j| j.id.clone())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

    let mut watch_dir = String::new();
    let mut next_run_at = None;
    let mut include_glob = input.include_glob.trim().to_string();
    if kind == "file" {
        let dir = input.watch_dir.trim();
        if dir.is_empty() {
            return Err("文件触发需要选择监听目录".into());
        }
        let p = std::path::PathBuf::from(dir);
        let ok =
            crate::automation::trigger::relative_under(&workspace, &p).is_some() || p == workspace;
        if !ok {
            return Err("监听目录必须在工作区内".into());
        }
        if !p.is_dir() {
            return Err(format!("监听目录不存在:{}", p.display()));
        }
        watch_dir = p.to_string_lossy().to_string();
        if include_glob.is_empty() {
            include_glob = "**/*".into();
        }
    } else {
        let spec = cron::parse(&input.schedule)?;
        let offset = cron::parse_offset(if input.timezone.trim().is_empty() {
            "local"
        } else {
            input.timezone.trim()
        })?;
        let now_tz = chrono::Local::now().with_timezone(&offset);
        next_run_at = spec.next_after(&now_tz).map(|t| t.to_rfc3339());
        include_glob = "**/*".into();
    }

    let job = run_store::Job {
        id,
        name: name.to_string(),
        kind: kind.to_string(),
        enabled: input.enabled,
        paused: input.paused,
        schedule: input.schedule.trim().to_string(),
        timezone: if input.timezone.trim().is_empty() {
            "local".into()
        } else {
            input.timezone.trim().to_string()
        },
        watch_dir,
        include_glob,
        ignore_glob: input.ignore_glob.trim().to_string(),
        debounce_ms: input.debounce_ms.clamp(200, 60_000),
        steps: input.steps,
        retry_max: input.retry_max.min(5),
        retry_base_ms: input.retry_base_ms.clamp(1_000, schedule::MAX_BACKOFF_MS),
        last_run_at: existing.as_ref().and_then(|j| j.last_run_at.clone()),
        next_run_at,
        created: existing
            .as_ref()
            .map(|j| j.created.clone())
            .unwrap_or_else(|| now.clone()),
        updated: now,
    };
    with_conn(|conn| run_store::save_job(conn, &job))?;
    Ok(job)
}

/// 列出全部计划。
#[tauri::command]
pub async fn automation_jobs_list() -> Result<Vec<run_store::Job>, String> {
    with_conn(run_store::list_jobs)
}

/// 删除计划及运行历史。
#[tauri::command]
pub async fn automation_job_delete(id: String) -> Result<(), String> {
    with_conn(|conn| run_store::delete_job(conn, &id))
}

/// 暂停/恢复计划。
#[tauri::command]
pub async fn automation_job_set_paused(id: String, paused: bool) -> Result<(), String> {
    with_conn(|conn| run_store::set_paused(conn, &id, paused))
}

/// 立即手动运行一次(与调度互斥,不会并发)。
#[tauri::command]
pub async fn automation_job_run_now(app: AppHandle, id: String) -> Result<String, String> {
    automation::spawn_run(&app, &id, "manual", "", 0)
        .ok_or_else(|| "计划正在运行或不存在".to_string())
}

/// 运行历史(可按计划过滤)。
#[tauri::command]
pub async fn automation_runs_list(
    job_id: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<run_store::Run>, String> {
    with_conn(|conn| run_store::list_runs(conn, job_id.as_deref(), limit.unwrap_or(50)))
}

/// 失败队列(可按次数重试)。
#[tauri::command]
pub async fn automation_failed_queue(limit: Option<usize>) -> Result<Vec<run_store::Run>, String> {
    with_conn(|conn| run_store::failed_queue(conn, limit.unwrap_or(50)))
}

/// 取消运行中的执行,或停止失败记录的重试。
#[tauri::command]
pub async fn automation_run_cancel(app: AppHandle, run_id: String) -> Result<(), String> {
    let run = with_conn(|conn| run_store::get_run(conn, &run_id))?
        .ok_or_else(|| format!("运行记录不存在:{run_id}"))?;
    if run.status == "running" {
        automation::request_cancel(&app, &run_id);
    }
    with_conn(|conn| run_store::cancel_run(conn, &run_id))
}

/// 手动重试一条失败记录(新运行,尝试次数从 0 计)。
#[tauri::command]
pub async fn automation_run_retry(app: AppHandle, run_id: String) -> Result<String, String> {
    let run = with_conn(|conn| run_store::get_run(conn, &run_id))?
        .ok_or_else(|| format!("运行记录不存在:{run_id}"))?;
    if run.status != "failed" && run.status != "cancelled" {
        return Err("只有失败或已取消的运行可以重试".into());
    }
    with_conn(|conn| run_store::clear_retry(conn, &run.id))?;
    automation::spawn_run(&app, &run.job_id, "retry", &run.input, 0)
        .ok_or_else(|| "计划正在运行或不存在".to_string())
}

/// 总开关与设置。
#[tauri::command]
pub async fn automation_settings_get() -> Result<settings::AutomationConfig, String> {
    Ok(settings::load(&crate::paths::data_dir()))
}

/// 保存设置并立即按新开关同步监听。
#[tauri::command]
pub async fn automation_settings_save(
    app: AppHandle,
    config: settings::AutomationConfig,
) -> Result<settings::AutomationConfig, String> {
    let cfg = settings::save(&crate::paths::data_dir(), &config)?;
    let jobs = with_conn(run_store::list_jobs)?;
    let _ = app
        .state::<crate::automation::AutomationState>()
        .watchers
        .sync(&app, &jobs, cfg.enabled);
    Ok(cfg)
}

/// 状态卡快照。
#[derive(Debug, Serialize)]
pub struct AutomationSnapshot {
    #[serde(flatten)]
    pub status: automation::AutomationStatus,
    pub failed: usize,
}

#[tauri::command]
pub async fn automation_status(app: AppHandle) -> Result<AutomationSnapshot, String> {
    let status = automation::status(&app)?;
    let failed = with_conn(|conn| run_store::failed_queue(conn, 500))?.len();
    Ok(AutomationSnapshot { status, failed })
}
