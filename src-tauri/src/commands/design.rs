//! 设计审计与渲染采集 IPC(只读):供 DevWorkbench 检查卡与内置 design_check 共用。

use std::path::PathBuf;

use crate::ui::design_audit::AuditReport;
use crate::ui::preview_probe::ProbeReport;

/// 静态设计审计;path 省略时审计当前会话工作区。
#[tauri::command]
pub fn dev_design_audit(
    path: Option<String>,
    session_id: Option<String>,
) -> Result<AuditReport, String> {
    let root = match path.map(|p| p.trim().to_string()) {
        Some(p) if !p.is_empty() => {
            let pb = PathBuf::from(&p);
            if !pb.is_dir() {
                return Err(format!("目录不存在: {p}"));
            }
            pb
        }
        _ => crate::fs::paths::resolve_workspace_root(session_id.as_deref())?,
    };
    Ok(crate::ui::design_audit::audit_dir(&root))
}

/// 用隐藏 WebView 采集本机页面;capture=true 时短暂显示并截图。
#[tauri::command]
pub async fn dev_preview_probe(
    url: String,
    capture: Option<bool>,
    session_id: Option<String>,
) -> Result<ProbeReport, String> {
    crate::ui::preview_probe::probe(&url, capture.unwrap_or(false), session_id.as_deref()).await
}
