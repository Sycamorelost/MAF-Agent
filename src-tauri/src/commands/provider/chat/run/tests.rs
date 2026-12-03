use super::*;

fn delta(text: &str) -> StreamChunk {
    StreamChunk::Delta {
        content: text.into(),
    }
}

fn push_n(entry: &RunEntry, n: usize) {
    for i in 0..n {
        entry.push(delta(&format!("d{i}")));
    }
}

#[test]
fn seq_starts_at_one_and_grows() {
    let e = RunEntry::new("r".into(), None);
    assert_eq!(e.push(delta("a")), 1);
    assert_eq!(e.push(delta("b")), 2);
    assert_eq!(e.push(delta("c")), 3);
}

#[test]
fn snapshot_returns_chunks_after_seq() {
    let e = RunEntry::new("r".into(), None);
    push_n(&e, 5);
    let (chunks, truncated) = e.snapshot(2);
    assert!(!truncated);
    assert_eq!(chunks.len(), 3);
    assert_eq!(chunks[0].seq, 3);
    assert!(e.snapshot(5).0.is_empty());
    assert_eq!(e.snapshot(0).0.len(), 5);
}

#[test]
fn ring_buffer_drops_oldest_and_flags_truncation() {
    let e = RunEntry::new("r".into(), None);
    push_n(&e, MAX_BUFFERED + 3);
    let (chunks, truncated) = e.snapshot(0);
    assert!(truncated, "丢弃过旧 chunk 必须标记 truncated");
    assert_eq!(chunks.len(), MAX_BUFFERED);
    assert_eq!(chunks[0].seq, 4);
    // after_seq 已越过丢弃水位则不算截断
    assert!(!e.snapshot(MAX_BUFFERED as u64).1);
}

#[test]
fn finish_is_idempotent_and_first_terminal_wins() {
    let e = RunEntry::new("r".into(), None);
    assert!(e.is_running());
    assert!(e.finish_once(RunStatus::Cancelled));
    assert!(!e.finish_once(RunStatus::Done));
    assert_eq!(e.status(), RunStatus::Cancelled);
    assert!(!e.is_running());
    assert!(
        lock_or_recover(&e.finished_at).is_some(),
        "终态必须记录完成时间供惰性清理"
    );
}

/// 取消命中应标记到 run 的取消令牌上;未知 id 返回 false。
#[test]
fn registry_cancel_marks_run_and_misses_unknown() {
    let reg = ChatRunRegistry::default();
    let entry = Arc::new(RunEntry::new("r1".into(), None));
    lock_or_recover(&reg.runs).insert("r1".into(), entry.clone());
    assert!(!entry.cancel.is_cancelled());
    assert!(reg.cancel("r1"), "已知 run 必须命中");
    assert!(entry.cancel.is_cancelled(), "命中后 run 必须标记为已取消");
    assert!(!reg.cancel("nope"), "未知 run 必须返回 false");
}

#[test]
fn running_entry_never_expires() {
    let e = RunEntry::new("r".into(), None);
    assert!(!e.expired(Duration::ZERO));
    e.finish_once(RunStatus::Done);
    assert!(e.expired(Duration::ZERO));
}

fn sink_with_memory_events() -> (RunSink, Arc<Mutex<rusqlite::Connection>>) {
    let conn = Arc::new(Mutex::new(rusqlite::Connection::open_in_memory().unwrap()));
    lock_or_recover(&conn)
        .execute_batch(
            "CREATE TABLE session_events(
               id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL,
               kind TEXT NOT NULL, payload TEXT NOT NULL,
               created TEXT NOT NULL DEFAULT '2026-01-01')",
        )
        .unwrap();
    let writer_conn = conn.clone();
    let writer: metrics::MetricsWriter = Arc::new(move |session_id, payload| {
        lock_or_recover(&writer_conn)
            .execute(
                "INSERT INTO session_events(session_id,kind,payload) VALUES(?1,'run_metrics',?2)",
                rusqlite::params![session_id.unwrap_or(""), payload],
            )
            .unwrap();
    });
    let builder = tauri::Builder::default();
    #[cfg(any(windows, target_os = "linux"))]
    let builder = builder.any_thread();
    let app = builder
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    let entry = Arc::new(RunEntry::new("r-metrics".into(), Some("s1".into())));
    let sink = RunSink {
        inner: Arc::new(SinkShared {
            app: app.handle().clone(),
            entry,
            state: Mutex::new(SinkState::default()),
            metrics: Mutex::new(RunMetrics::with_writer("r-metrics".into(), writer)),
        }),
    };
    (sink, conn)
}

fn stored_metrics(conn: &Arc<Mutex<rusqlite::Connection>>) -> Vec<serde_json::Value> {
    let conn = lock_or_recover(conn);
    let mut stmt = conn
        .prepare("SELECT payload FROM session_events ORDER BY id")
        .unwrap();
    stmt.query_map([], |row| {
        let text: String = row.get(0)?;
        Ok(serde_json::from_str(&text).unwrap())
    })
    .unwrap()
    .map(|row| row.unwrap())
    .collect()
}

#[test]
fn metrics_observe_coalesced_events_tools_and_finish_once() {
    let (sink, conn) = sink_with_memory_events();
    sink.send(delta("hel")).unwrap();
    sink.send(delta("lo")).unwrap();
    sink.note_tool_round();
    sink.send(StreamChunk::ToolCallStarted {
        tool_call_id: "call1".into(),
        tool_name: "fs_read".into(),
        server_name: "builtin".into(),
        arguments: None,
    })
    .unwrap();
    sink.send(StreamChunk::ToolCallResult {
        tool_call_id: "call1".into(),
        tool_name: "fs_read".into(),
        server_name: "builtin".into(),
        content: "ok".into(),
        ok: true,
        arguments: None,
        elapsed_ms: Some(23),
        log_id: None,
    })
    .unwrap();
    sink.record_usage(10, 5, Some(99), false);
    sink.send(StreamChunk::Done {
        finish_reason: None,
        prompt_tokens: None,
        completion_tokens: None,
        total_tokens: None,
        reasoning_tokens: None,
        cached_tokens: None,
        cache_write_tokens: None,
        uncached_input_tokens: None,
        cache_mode: crate::provider::CacheMode::Unknown,
    })
    .unwrap();
    sink.finish(RunStatus::Done);
    sink.finish(RunStatus::Done);

    let rows = stored_metrics(&conn);
    assert_eq!(rows.len(), 1, "重复收尾也只能落一次");
    let m = &rows[0];
    assert_eq!(m["event_count"], 4, "两个 Delta 合并后只算一个事件");
    assert!(m["ttft_ms"].is_number());
    assert_eq!(m["tool_rounds"], 1);
    assert_eq!(m["tools"][0]["elapsed_ms"], 23);
    assert_eq!(m["tools"][0]["status"], "success");
    assert_eq!(m["input_tokens"], 10);
    assert_eq!(m["output_tokens"], 5);
    assert_eq!(m["cost_nano"], 99);
    assert_eq!(m["status"], "done");
}

#[test]
fn metrics_failure_and_cancellation_are_persisted_once() {
    for status in [RunStatus::Error, RunStatus::Cancelled] {
        let (sink, conn) = sink_with_memory_events();
        if status == RunStatus::Error {
            sink.send(StreamChunk::Error {
                message: "failed".into(),
            })
            .unwrap();
            // 流错误后 record_success 才返回用量，最终事件仍须包含它。
            sink.record_usage(7, 3, None, true);
        } else {
            sink.send(StreamChunk::ToolCallStarted {
                tool_call_id: "open".into(),
                tool_name: "shell_exec".into(),
                server_name: "builtin".into(),
                arguments: None,
            })
            .unwrap();
        }
        sink.finish(status);
        sink.finish(RunStatus::Done);
        let rows = stored_metrics(&conn);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["status"], serde_json::to_value(status).unwrap());
        if status == RunStatus::Error {
            assert_eq!(rows[0]["input_tokens"], 7);
            assert_eq!(rows[0]["estimated_rounds"], 1);
        } else {
            assert_eq!(rows[0]["tools"][0]["status"], "cancelled");
            assert!(rows[0]["tools"][0]["elapsed_ms"].is_number());
        }
    }
}

#[test]
fn metrics_payload_keeps_aggregates_when_tool_details_overflow() {
    let (sink, conn) = sink_with_memory_events();
    for i in 0..80 {
        sink.send(StreamChunk::ToolCallResult {
            tool_call_id: format!("call-{i}"),
            tool_name: format!("工具-{i}-{}", "长名称".repeat(12)),
            server_name: "builtin".into(),
            content: String::new(),
            ok: i % 2 == 0,
            arguments: None,
            elapsed_ms: Some(i),
            log_id: None,
        })
        .unwrap();
    }
    sink.finish(RunStatus::Error);
    let rows = stored_metrics(&conn);
    assert_eq!(rows.len(), 1);
    let text = rows[0].to_string();
    assert!(text.chars().count() <= 4_000);
    assert_eq!(rows[0]["tool_calls"], 80);
    assert_eq!(rows[0]["tools_truncated"], true);
    assert!(rows[0]["omitted_tools"].as_u64().unwrap() > 0);
}
