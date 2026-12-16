//! W2.6 诊断 IPC:只读失败计数 + 本地诊断包生成(自动脱敏)。

use chrono::Local;
use serde_json::json;

use crate::fs::diagnostics_bundle::{self, BundleReport};

#[tauri::command]
pub async fn diagnostics_failure_counts() -> Result<crate::diagnostics::FailureCounts, String> {
    Ok(crate::diagnostics::failure_counts())
}

/// 统计表行数;数据库未初始化或查询失败时按 0 处理(诊断包不应因此失败)。
fn table_counts() -> serde_json::Value {
    if !crate::db::is_initialized() {
        return json!({});
    }
    let Ok(conn) = crate::db::conn().lock() else {
        return json!({});
    };
    let mut map = serde_json::Map::new();
    for table in ["sessions", "messages", "notes", "memory_entries"] {
        let n: i64 = conn
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap_or(0);
        map.insert(table.to_string(), json!(n));
    }
    serde_json::Value::Object(map)
}

fn build_manifest(data_dir: &std::path::Path) -> serde_json::Value {
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "time": Local::now().to_rfc3339(),
        "failures": crate::diagnostics::failure_counts(),
        "tables": table_counts(),
        "switches": {
            "encryption": crate::field_crypt::load_config(data_dir).enabled,
        },
    })
}

/// 尽力打开诊断包所在目录;失败只记日志。
fn open_dir(dir: &std::path::Path) {
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(e) = std::process::Command::new(opener).arg(dir).spawn() {
        log::warn!("打开诊断包目录失败: {e}");
    }
}

/// 生成诊断包:只含白名单设置与脱敏日志,创建后在文件管理器中定位。
#[tauri::command]
pub async fn diagnostics_create_bundle() -> Result<BundleReport, String> {
    let data = crate::paths::data_dir();
    let manifest = build_manifest(&data);
    let report = diagnostics_bundle::create_in(&data, &manifest, Local::now())?;
    if let Some(parent) = std::path::Path::new(&report.path).parent() {
        open_dir(parent);
    }
    Ok(report)
}
