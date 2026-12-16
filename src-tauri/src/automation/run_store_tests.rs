//! `run_store` 的计划/运行持久化测试(单独文件避免主模块超行数守卫)。

use super::*;
use crate::db::schema;

fn mem() -> Connection {
    let c = Connection::open_in_memory().unwrap();
    schema::migrate(&c).unwrap();
    c
}

fn job(id: &str) -> Job {
    let t = now();
    Job {
        id: id.into(),
        name: "每日扫描".into(),
        kind: "schedule".into(),
        enabled: true,
        paused: false,
        schedule: "0 9 * * *".into(),
        timezone: "local".into(),
        watch_dir: String::new(),
        include_glob: "**/*".into(),
        ignore_glob: String::new(),
        debounce_ms: 1500,
        steps: r#"{"steps":[{"type":"notify","text":"ok"}]}"#.into(),
        retry_max: 2,
        retry_base_ms: 30_000,
        last_run_at: None,
        next_run_at: None,
        created: t.clone(),
        updated: t,
    }
}

#[test]
fn job_roundtrip_update_and_delete() {
    let conn = mem();
    save_job(&conn, &job("j1")).unwrap();
    let mut j = get_job(&conn, "j1").unwrap().unwrap();
    assert_eq!(j.name, "每日扫描");
    j.name = "改名".into();
    j.paused = true;
    save_job(&conn, &j).unwrap();
    assert_eq!(list_jobs(&conn).unwrap().len(), 1);
    assert_eq!(get_job(&conn, "j1").unwrap().unwrap().name, "改名");
    set_paused(&conn, "j1", false).unwrap();
    assert!(!get_job(&conn, "j1").unwrap().unwrap().paused);
    set_next_run(&conn, "j1", Some("2026-12-09T09:00:00+08:00")).unwrap();
    assert!(get_job(&conn, "j1").unwrap().unwrap().next_run_at.is_some());
    start_run(&conn, "j1", "manual", "x", 0).unwrap();
    delete_job(&conn, "j1").unwrap();
    assert!(get_job(&conn, "j1").unwrap().is_none());
    assert!(list_runs(&conn, Some("j1"), 10).unwrap().is_empty());
    assert!(set_paused(&conn, "missing", true).is_err());
}

#[test]
fn run_lifecycle_history_and_failure_queue() {
    let conn = mem();
    save_job(&conn, &job("j1")).unwrap();
    let run = start_run(&conn, "j1", "schedule", "in", 0).unwrap();
    assert_eq!(run.status, "running");
    finish_run(
        &conn,
        &run.id,
        "failed",
        "",
        "磁盘只读",
        120,
        Some("2999-01-01T00:00:00+08:00"),
    )
    .unwrap();
    let got = get_run(&conn, &run.id).unwrap().unwrap();
    assert_eq!(got.status, "failed");
    assert_eq!(got.error, "磁盘只读");
    assert_eq!(failed_queue(&conn, 10).unwrap().len(), 1);
    // 未来时间不进入到点重试
    assert!(
        due_retries(&conn, "2026-12-09T09:00:00+08:00")
            .unwrap()
            .is_empty()
    );
    // 过去时间可重试
    finish_run(
        &conn,
        &run.id,
        "failed",
        "",
        "再次失败",
        10,
        Some("2026-01-01T00:00:00+08:00"),
    )
    .unwrap();
    assert_eq!(
        due_retries(&conn, "2026-12-09T09:00:00+08:00")
            .unwrap()
            .len(),
        1
    );
    cancel_run(&conn, &run.id).unwrap();
    assert_eq!(
        get_run(&conn, &run.id).unwrap().unwrap().status,
        "cancelled"
    );
    assert!(cancel_run(&conn, &run.id).is_err());
}

#[test]
fn prune_keeps_newest_and_running_count() {
    let conn = mem();
    save_job(&conn, &job("j1")).unwrap();
    for i in 0..5 {
        let r = start_run(&conn, "j1", "manual", &format!("in{i}"), 0).unwrap();
        if i < 4 {
            finish_run(&conn, &r.id, "success", "ok", "", 1, None).unwrap();
        }
    }
    prune_runs(&conn, "j1", 2).unwrap();
    assert_eq!(list_runs(&conn, Some("j1"), 10).unwrap().len(), 2);
}
