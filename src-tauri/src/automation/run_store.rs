//! 自动化计划与运行历史的 SQLite 存取(W3 / R-4)。
//!
//! 计划持久化在 `automation_jobs`,每次执行写入 `automation_runs`;
//! 失败记录带 `retry_at` 形成重试队列,重启后仍可继续。

use chrono::{DateTime, Local};
use rusqlite::{Connection, OptionalExtension, Row};

pub use super::model::{Job, Run};

fn now() -> String {
    Local::now().to_rfc3339()
}

fn opt_nonempty(v: Option<String>) -> Option<String> {
    v.filter(|s| !s.trim().is_empty())
}

fn row_to_job(r: &Row) -> rusqlite::Result<Job> {
    Ok(Job {
        id: r.get(0)?,
        name: r.get(1)?,
        kind: r.get(2)?,
        enabled: r.get::<_, i64>(3)? != 0,
        paused: r.get::<_, i64>(4)? != 0,
        schedule: r.get(5)?,
        timezone: r.get(6)?,
        watch_dir: r.get(7)?,
        include_glob: r.get(8)?,
        ignore_glob: r.get(9)?,
        debounce_ms: r.get::<_, i64>(10)?.max(0) as u64,
        steps: r.get(11)?,
        retry_max: r.get::<_, i64>(12)?.max(0) as u32,
        retry_base_ms: r.get::<_, i64>(13)?.max(0) as u64,
        last_run_at: opt_nonempty(r.get(14)?),
        next_run_at: opt_nonempty(r.get(15)?),
        created: r.get(16)?,
        updated: r.get(17)?,
    })
}

const JOB_COLS: &str = "id,name,kind,enabled,paused,schedule,timezone,watch_dir,include_glob,\
     ignore_glob,debounce_ms,steps,retry_max,retry_base_ms,last_run_at,next_run_at,created,updated";

fn row_to_run(r: &Row) -> rusqlite::Result<Run> {
    Ok(Run {
        id: r.get(0)?,
        job_id: r.get(1)?,
        trigger: r.get(2)?,
        status: r.get(3)?,
        started_at: r.get(4)?,
        finished_at: opt_nonempty(r.get(5)?),
        duration_ms: r.get::<_, i64>(6)?.max(0) as u64,
        input: r.get(7)?,
        output: r.get(8)?,
        error: r.get(9)?,
        attempts: r.get::<_, i64>(10)?.max(0) as u32,
        retry_at: opt_nonempty(r.get(11)?),
        notified: r.get::<_, i64>(12)? != 0,
    })
}

const RUN_COLS: &str = "id,job_id,trigger,status,started_at,finished_at,duration_ms,input,output,\
     error,attempts,retry_at,notified";

/// 新建或更新计划(按 id upsert)。
pub fn save_job(conn: &Connection, job: &Job) -> Result<(), String> {
    conn.execute(
        "INSERT INTO automation_jobs(id,name,kind,enabled,paused,schedule,timezone,watch_dir,
            include_glob,ignore_glob,debounce_ms,steps,retry_max,retry_base_ms,last_run_at,
            next_run_at,created,updated)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18)
         ON CONFLICT(id) DO UPDATE SET
            name=excluded.name, kind=excluded.kind, enabled=excluded.enabled,
            paused=excluded.paused, schedule=excluded.schedule, timezone=excluded.timezone,
            watch_dir=excluded.watch_dir, include_glob=excluded.include_glob,
            ignore_glob=excluded.ignore_glob, debounce_ms=excluded.debounce_ms,
            steps=excluded.steps, retry_max=excluded.retry_max,
            retry_base_ms=excluded.retry_base_ms, last_run_at=excluded.last_run_at,
            next_run_at=excluded.next_run_at, updated=excluded.updated",
        rusqlite::params![
            job.id,
            job.name,
            job.kind,
            job.enabled as i64,
            job.paused as i64,
            job.schedule,
            job.timezone,
            job.watch_dir,
            job.include_glob,
            job.ignore_glob,
            job.debounce_ms as i64,
            job.steps,
            job.retry_max as i64,
            job.retry_base_ms as i64,
            job.last_run_at,
            job.next_run_at,
            job.created,
            job.updated,
        ],
    )
    .map_err(|e| format!("自动化计划写入失败: {e}"))?;
    Ok(())
}

/// 列出全部计划(按创建时间正序)。
pub fn list_jobs(conn: &Connection) -> Result<Vec<Job>, String> {
    let mut st = conn
        .prepare(&format!(
            "SELECT {JOB_COLS} FROM automation_jobs ORDER BY created ASC, id ASC"
        ))
        .map_err(|e| format!("自动化计划查询失败: {e}"))?;
    let rows = st
        .query_map([], row_to_job)
        .map_err(|e| format!("自动化计划读取失败: {e}"))?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| format!("自动化计划解析失败: {e}"))
}

/// 读取单个计划。
pub fn get_job(conn: &Connection, id: &str) -> Result<Option<Job>, String> {
    conn.query_row(
        &format!("SELECT {JOB_COLS} FROM automation_jobs WHERE id=?1"),
        [id],
        row_to_job,
    )
    .optional()
    .map_err(|e| format!("自动化计划读取失败: {e}"))
}

/// 删除计划及其运行记录。
pub fn delete_job(conn: &Connection, id: &str) -> Result<(), String> {
    conn.execute("DELETE FROM automation_runs WHERE job_id=?1", [id])
        .map_err(|e| format!("自动化运行记录删除失败: {e}"))?;
    conn.execute("DELETE FROM automation_jobs WHERE id=?1", [id])
        .map_err(|e| format!("自动化计划删除失败: {e}"))?;
    Ok(())
}

/// 暂停/恢复计划(暂停期间不调度、不监听)。
pub fn set_paused(conn: &Connection, id: &str, paused: bool) -> Result<(), String> {
    let n = conn
        .execute(
            "UPDATE automation_jobs SET paused=?1, updated=?2 WHERE id=?3",
            rusqlite::params![paused as i64, now(), id],
        )
        .map_err(|e| format!("自动化计划更新失败: {e}"))?;
    if n == 0 {
        return Err(format!("计划不存在:{id}"));
    }
    Ok(())
}

/// 写回下次运行时间(None 清除)。
pub fn set_next_run(conn: &Connection, id: &str, next: Option<&str>) -> Result<(), String> {
    conn.execute(
        "UPDATE automation_jobs SET next_run_at=?1, updated=?2 WHERE id=?3",
        rusqlite::params![next, now(), id],
    )
    .map_err(|e| format!("自动化计划更新失败: {e}"))?;
    Ok(())
}

/// 写回最近运行时间。
pub fn set_last_run(conn: &Connection, id: &str, at: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE automation_jobs SET last_run_at=?1 WHERE id=?2",
        rusqlite::params![at, id],
    )
    .map_err(|e| format!("自动化计划更新失败: {e}"))?;
    Ok(())
}

/// 创建运行记录(状态 running)。
pub fn start_run(
    conn: &Connection,
    job_id: &str,
    trigger: &str,
    input: &str,
    attempts: u32,
) -> Result<Run, String> {
    let run = Run {
        id: uuid::Uuid::new_v4().to_string(),
        job_id: job_id.into(),
        trigger: trigger.into(),
        status: "running".into(),
        started_at: now(),
        finished_at: None,
        duration_ms: 0,
        input: input.into(),
        output: String::new(),
        error: String::new(),
        attempts,
        retry_at: None,
        notified: false,
    };
    conn.execute(
        "INSERT INTO automation_runs(id,job_id,trigger,status,started_at,duration_ms,input,attempts)
         VALUES(?1,?2,?3,?4,?5,0,?6,?7)",
        rusqlite::params![
            run.id,
            run.job_id,
            run.trigger,
            run.status,
            run.started_at,
            run.input,
            run.attempts as i64
        ],
    )
    .map_err(|e| format!("自动化运行记录创建失败: {e}"))?;
    Ok(run)
}

/// 结束运行:写入状态、输出、失败原因、耗时与下次重试时间。
pub fn finish_run(
    conn: &Connection,
    run_id: &str,
    status: &str,
    output: &str,
    error: &str,
    duration_ms: u64,
    retry_at: Option<&str>,
) -> Result<(), String> {
    conn.execute(
        "UPDATE automation_runs SET status=?1, output=?2, error=?3, duration_ms=?4,
            retry_at=?5, finished_at=?6 WHERE id=?7",
        rusqlite::params![
            status,
            output,
            error,
            duration_ms as i64,
            retry_at,
            now(),
            run_id
        ],
    )
    .map_err(|e| format!("自动化运行记录更新失败: {e}"))?;
    Ok(())
}

/// 读取单条运行记录。
pub fn get_run(conn: &Connection, id: &str) -> Result<Option<Run>, String> {
    conn.query_row(
        &format!("SELECT {RUN_COLS} FROM automation_runs WHERE id=?1"),
        [id],
        row_to_run,
    )
    .optional()
    .map_err(|e| format!("自动化运行记录读取失败: {e}"))
}

/// 列出运行历史(可按计划过滤,最新在前)。
pub fn list_runs(
    conn: &Connection,
    job_id: Option<&str>,
    limit: usize,
) -> Result<Vec<Run>, String> {
    let limit = limit.clamp(1, 500) as i64;
    let mut st = match job_id {
        Some(_) => conn.prepare(&format!(
            "SELECT {RUN_COLS} FROM automation_runs WHERE job_id=?1 \
             ORDER BY started_at DESC, id DESC LIMIT ?2"
        )),
        None => conn.prepare(&format!(
            "SELECT {RUN_COLS} FROM automation_runs \
             ORDER BY started_at DESC, id DESC LIMIT ?1"
        )),
    }
    .map_err(|e| format!("自动化运行记录查询失败: {e}"))?;
    let rows = match job_id {
        Some(id) => st.query_map(rusqlite::params![id, limit], row_to_run),
        None => st.query_map(rusqlite::params![limit], row_to_run),
    }
    .map_err(|e| format!("自动化运行记录读取失败: {e}"))?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| format!("自动化运行记录解析失败: {e}"))
}

/// 失败/取消但仍可处理的队列(最新在前)。
pub fn failed_queue(conn: &Connection, limit: usize) -> Result<Vec<Run>, String> {
    let limit = limit.clamp(1, 500) as i64;
    let mut st = conn
        .prepare(&format!(
            "SELECT {RUN_COLS} FROM automation_runs WHERE status='failed' \
             ORDER BY started_at DESC, id DESC LIMIT ?1"
        ))
        .map_err(|e| format!("失败队列查询失败: {e}"))?;
    let rows = st
        .query_map([limit], row_to_run)
        .map_err(|e| format!("失败队列读取失败: {e}"))?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| format!("失败队列解析失败: {e}"))
}

/// 到点可重试的失败记录(字符串比较对同偏移 RFC3339 有效,仍逐条解析兜底)。
pub fn due_retries(conn: &Connection, now: &str) -> Result<Vec<Run>, String> {
    let cutoff = DateTime::parse_from_rfc3339(now).map_err(|e| format!("当前时间非法: {e}"))?;
    let mut st = conn
        .prepare(&format!(
            "SELECT {RUN_COLS} FROM automation_runs \
             WHERE status='failed' AND retry_at IS NOT NULL AND retry_at<>''"
        ))
        .map_err(|e| format!("重试队列查询失败: {e}"))?;
    let rows = st
        .query_map([], row_to_run)
        .map_err(|e| format!("重试队列读取失败: {e}"))?;
    let mut out = Vec::new();
    for r in rows {
        let run = r.map_err(|e| format!("重试队列解析失败: {e}"))?;
        let due = run
            .retry_at
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|t| t <= cutoff)
            .unwrap_or(false);
        if due {
            out.push(run);
        }
    }
    Ok(out)
}

/// 取消运行:排队中的失败记录直接停掉重试;运行中的标记为取消。
pub fn cancel_run(conn: &Connection, id: &str) -> Result<(), String> {
    let n = conn
        .execute(
            "UPDATE automation_runs SET status='cancelled', retry_at=NULL, finished_at=?1 \
             WHERE id=?2 AND status IN ('running','failed')",
            rusqlite::params![now(), id],
        )
        .map_err(|e| format!("取消运行失败: {e}"))?;
    if n == 0 {
        return Err(format!("该运行不可取消:{id}"));
    }
    Ok(())
}

/// 重试已受理:清除 retry_at,避免同一失败被反复取出。
pub fn clear_retry(conn: &Connection, id: &str) -> Result<(), String> {
    conn.execute("UPDATE automation_runs SET retry_at=NULL WHERE id=?1", [id])
        .map_err(|e| format!("重试标记清理失败: {e}"))?;
    Ok(())
}

/// 每个计划仅保留最近 `keep` 条运行记录。
pub fn prune_runs(conn: &Connection, job_id: &str, keep: usize) -> Result<usize, String> {
    let keep = keep.max(1) as i64;
    let n = conn
        .execute(
            "DELETE FROM automation_runs WHERE job_id=?1 AND id NOT IN (
                SELECT id FROM automation_runs WHERE job_id=?1
                ORDER BY started_at DESC, id DESC LIMIT ?2)",
            rusqlite::params![job_id, keep],
        )
        .map_err(|e| format!("运行记录清理失败: {e}"))?;
    Ok(n)
}

#[cfg(test)]
#[path = "run_store_tests.rs"]
mod tests;
