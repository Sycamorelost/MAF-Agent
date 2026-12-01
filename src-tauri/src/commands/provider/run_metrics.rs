//! chat run_metrics 查询与 JSON / CSV 文件导出。

use std::path::Path;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunMetricEvent {
    pub id: i64,
    pub session_id: String,
    pub created: String,
    pub payload: Value,
}

fn list_on(
    conn: &Connection,
    session_id: Option<&str>,
    limit: Option<u32>,
) -> Result<Vec<RunMetricEvent>, String> {
    let limit = limit.unwrap_or(100).clamp(1, 1_000);
    let mut stmt = conn
        .prepare(
            "SELECT id, session_id, payload, created FROM session_events \
             WHERE kind='run_metrics' AND (?1 IS NULL OR session_id=?1) \
             ORDER BY id DESC LIMIT ?2",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![session_id, limit], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        let (id, session_id, payload, created) = row.map_err(|e| e.to_string())?;
        out.push(RunMetricEvent {
            id,
            session_id,
            created,
            payload: serde_json::from_str(&payload)
                .unwrap_or_else(|_| json!({ "unparsed_payload": payload })),
        });
    }
    Ok(out)
}

async fn list(
    session_id: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<RunMetricEvent>, String> {
    if let Some(sid) = session_id.as_deref() {
        crate::memory::validate_id(sid)?;
    }
    crate::db::with_conn_blocking(move |conn| list_on(conn, session_id.as_deref(), limit)).await
}

/// 按会话过滤，或跨会话读取最近 N 条 run_metrics（默认 100，倒序）。
#[tauri::command]
pub async fn list_run_metrics(
    session_id: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<RunMetricEvent>, String> {
    list(session_id, limit).await
}

fn csv_field(value: &str) -> String {
    if value.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn value_text(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
    }
}

fn csv(records: &[RunMetricEvent]) -> String {
    const HEADERS: &[&str] = &[
        "id",
        "session_id",
        "created",
        "run_id",
        "status",
        "ttft_ms",
        "total_ms",
        "event_count",
        "model_rounds",
        "tool_rounds",
        "tool_calls",
        "tool_calls_ok",
        "tool_calls_failed",
        "tool_elapsed_ms",
        "input_tokens",
        "output_tokens",
        "total_tokens",
        "estimated_rounds",
        "cost_nano",
        "cost_complete",
        "tools_truncated",
        "tools_json",
    ];
    let mut out = HEADERS.join(",");
    out.push_str("\r\n");
    for record in records {
        let p = &record.payload;
        let fields = [
            record.id.to_string(),
            record.session_id.clone(),
            record.created.clone(),
            value_text(p.get("run_id")),
            value_text(p.get("status")),
            value_text(p.get("ttft_ms")),
            value_text(p.get("total_ms")),
            value_text(p.get("event_count")),
            value_text(p.get("model_rounds")),
            value_text(p.get("tool_rounds")),
            value_text(p.get("tool_calls")),
            value_text(p.get("tool_calls_ok")),
            value_text(p.get("tool_calls_failed")),
            value_text(p.get("tool_elapsed_ms")),
            value_text(p.get("input_tokens")),
            value_text(p.get("output_tokens")),
            value_text(p.get("total_tokens")),
            value_text(p.get("estimated_rounds")),
            value_text(p.get("cost_nano")),
            value_text(p.get("cost_complete")),
            value_text(p.get("tools_truncated")),
            value_text(p.get("tools")),
        ];
        out.push_str(&fields.map(|f| csv_field(&f)).join(","));
        out.push_str("\r\n");
    }
    out
}

fn write_records(records: &[RunMetricEvent], format: &str, target: &Path) -> Result<(), String> {
    let content = match format {
        "json" => serde_json::to_string_pretty(records).map_err(|e| e.to_string())?,
        "csv" => csv(records),
        _ => return Err("导出格式仅支持 json 或 csv".into()),
    };
    std::fs::write(target, content).map_err(|e| format!("写入 {} 失败: {e}", target.display()))
}

/// 导出到原生另存为对话框签发的路径；overwrite 沿用通用 H-2 覆盖确认语义。
#[tauri::command]
pub async fn export_run_metrics(
    tokens: tauri::State<'_, crate::export::ExportPathTokens>,
    session_id: Option<String>,
    limit: Option<u32>,
    format: String,
    token: String,
    overwrite: bool,
) -> Result<String, String> {
    let extension = match format.as_str() {
        "json" | "csv" => format.as_str(),
        _ => return Err("导出格式仅支持 json 或 csv".into()),
    };
    let picked = tokens.resolve(&token)?;
    let target = crate::export::ensure_export_path(&picked.display().to_string(), extension)?;
    crate::export::ensure_writable(&target, overwrite)?;
    let records = list(session_id, limit).await?;
    write_records(&records, &format, &target)?;
    Ok(target.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE session_events(
               id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL,
               kind TEXT NOT NULL, payload TEXT NOT NULL,
               created TEXT NOT NULL DEFAULT '2026-01-01 00:00:00')",
        )
        .unwrap();
        conn
    }

    fn record(payload: Value) -> RunMetricEvent {
        RunMetricEvent {
            id: 1,
            session_id: "s,1".into(),
            created: "2026-01-01 00:00:00".into(),
            payload,
        }
    }

    #[test]
    fn query_filters_session_and_recent_limit() {
        let conn = conn();
        for (sid, kind) in [
            ("s1", "run_metrics"),
            ("s2", "run_metrics"),
            ("s1", "request"),
        ] {
            conn.execute(
                "INSERT INTO session_events(session_id,kind,payload) VALUES(?1,?2,'{}')",
                params![sid, kind],
            )
            .unwrap();
        }
        let all = list_on(&conn, None, Some(1)).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].session_id, "s2");
        assert_eq!(list_on(&conn, Some("s1"), None).unwrap().len(), 1);
    }

    #[test]
    fn csv_escapes_comma_quote_and_newline() {
        let text = csv(&[record(json!({
            "run_id": "r,\"1\"\nnext", "status": "error", "tools": []
        }))]);
        assert!(text.contains("\"s,1\""));
        assert!(text.contains("\"r,\"\"1\"\"\nnext\""));
        let lines = text.split("\r\n").collect::<Vec<_>>();
        assert_eq!(lines[0].split(',').count(), 22);
    }

    #[test]
    fn json_and_csv_exports_write_real_files() {
        let dir = std::env::temp_dir().join(format!("run-metrics-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let records = vec![record(json!({"run_id":"r1","total_tokens":42}))];
        for format in ["json", "csv"] {
            let path = dir.join(format!("metrics.{format}"));
            write_records(&records, format, &path).unwrap();
            let text = std::fs::read_to_string(path).unwrap();
            assert!(text.contains("r1"));
            if format == "json" {
                let parsed: Vec<RunMetricEvent> = serde_json::from_str(&text).unwrap();
                assert_eq!(parsed[0].payload["total_tokens"], 42);
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
