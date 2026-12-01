//! 工具审计的异步写入入口:项目归因、锁等待与 SQLite 写入统一下沉到阻塞线程池。

use rusqlite::OptionalExtension;
use serde_json::Value;

pub(crate) async fn record_tool_log(
    session_id: Option<&str>,
    tool_name: &str,
    args: &Value,
    content: &str,
) -> Option<i64> {
    let sid = session_id?.to_string();
    if !crate::db::is_initialized() {
        return None;
    }
    let tool_name = tool_name.to_string();
    let target_path = args
        .get("path")
        .and_then(|v| v.as_str())
        .or_else(|| args.get("dest").and_then(|v| v.as_str()))
        .or_else(|| args.get("command").and_then(|v| v.as_str()))
        .map(str::to_string);
    let args_preview = serde_json::to_string(args).ok();
    let content = content.to_string();

    crate::db::with_conn_blocking(move |conn| {
        let project_id: Option<String> = conn
            .query_row(
                "SELECT project_id FROM sessions WHERE id=?1",
                [&sid],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .flatten();
        Ok::<_, String>(crate::db::tool_log::record_on(
            conn,
            &sid,
            project_id.as_deref(),
            &tool_name,
            target_path.as_deref(),
            args_preview.as_deref(),
            &content,
        ))
    })
    .await
    .ok()
    .flatten()
}
