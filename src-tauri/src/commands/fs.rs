#![allow(dead_code)]

//! 工作区文件命令 —— 供设置页 / Agent 内置工具调用。
//!
//! 路径支持绝对路径(无沙箱),相对路径按工作区解析;写/删前自动备份,可用 `fs_restore` 回滚。

use tauri::AppHandle;

use crate::fs::{backup, text};

/// 工作区信息(根目录与备份目录)。
#[tauri::command]
pub async fn fs_workspace_info(session_id: Option<String>) -> Result<serde_json::Value, String> {
    let root = text::root_for_session(session_id.as_deref())?;
    Ok(serde_json::json!({
        "root": root.display().to_string(),
        "backups": backup::backup_dir().display().to_string(),
    }))
}

/// 列出工作区目录(缺省为根目录)。
#[tauri::command]
pub async fn fs_list(
    rel: Option<String>,
    session_id: Option<String>,
) -> Result<Vec<text::FileEntry>, String> {
    text::list(rel.as_deref().unwrap_or(""), session_id.as_deref())
}

/// 读取文本文件(默认上限 20 万字符;offset 用于分页续读)。
#[tauri::command]
pub async fn fs_read_text(
    path: String,
    offset: Option<usize>,
    max_chars: Option<usize>,
    session_id: Option<String>,
) -> Result<String, String> {
    text::read_text(&path, offset, max_chars, session_id.as_deref())
}

/// 写入文本文件(自动创建父目录;覆盖前备份)。
///
/// I5:写盘成功后登记一条 kind=artifact 记忆条目并推送状态岛更新
/// (失败只告警,不影响写盘结果)。
#[tauri::command]
pub async fn fs_write_text(
    path: String,
    content: String,
    session_id: Option<String>,
    app: AppHandle,
) -> Result<text::WriteResult, String> {
    let result = text::write_text(&path, &content, session_id.as_deref())?;
    super::island::record_artifact(&app, &result.rel, result.bytes, session_id.as_deref());
    Ok(result)
}

/// 删除文件(先备份)。
#[tauri::command]
pub async fn fs_delete(
    path: String,
    session_id: Option<String>,
) -> Result<text::WriteResult, String> {
    text::delete(&path, session_id.as_deref())
}

/// 精确读取整份文本(变更集冲突检测用)。
///
/// 与 `fs_read_text` 的区别:不存在返回 None,超过上限直接报错,
/// **不返回截断内容**——否则散列会基于半截文件,导致误判“无冲突”。
#[derive(Debug, Clone, serde::Serialize)]
pub struct FsSnapshot {
    pub text: String,
    pub bytes: u64,
}

#[tauri::command]
pub async fn fs_read_snapshot(
    path: String,
    max_bytes: Option<u64>,
    session_id: Option<String>,
) -> Result<Option<FsSnapshot>, String> {
    let root = text::root_for_session(session_id.as_deref())?;
    let abs = crate::fs::paths::resolve_guarded(&root, &path)?;
    let meta = match std::fs::metadata(&abs) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("读取文件状态失败: {e}")),
    };
    if !meta.is_file() {
        return Ok(None);
    }
    let limit = max_bytes.unwrap_or(4 * 1024 * 1024);
    if meta.len() > limit {
        return Err(format!(
            "文件 {}MB 超过精确读取上限 {}MB,已拒绝以免基于截断内容做冲突检测",
            meta.len() / 1024 / 1024,
            limit / 1024 / 1024
        ));
    }
    let bytes = std::fs::read(&abs).map_err(|e| format!("读取文件失败: {e}"))?;
    Ok(Some(FsSnapshot {
        text: String::from_utf8_lossy(&bytes).to_string(),
        bytes: meta.len(),
    }))
}

/// 列出最近的备份。
/// `session_id` 为 Some 时只返回该会话触发的备份;None 时返回全部。
#[tauri::command]
pub async fn fs_backup_list(session_id: Option<String>) -> Vec<backup::BackupEntry> {
    backup::list(session_id.as_deref())
}

/// 恢复到指定备份(恢复前会对当前文件再做一次快照)。
#[tauri::command]
pub async fn fs_restore(id: String, session_id: Option<String>) -> Result<String, String> {
    let root = text::root_for_session(session_id.as_deref())?;
    backup::restore(&root, &id)
}

/// 在资源管理器中打开工作区目录。
#[tauri::command]
pub async fn fs_open_workspace(session_id: Option<String>) -> Result<(), String> {
    open_dir(&text::root_for_session(session_id.as_deref())?)
}

/// 弹出系统文件夹选择器,返回用户选中的目录(用于设置默认工作区)。
#[tauri::command]
pub async fn fs_pick_workspace_dir(app: tauri::AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    // tauri-plugin-dialog 2.x blocking_* API 需在 spawn_blocking 中调用
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .blocking_pick_folder()
            .and_then(|p| p.into_path().ok())
            .map(|p| p.display().to_string())
    })
    .await
    .ok()
    .flatten();
    if let Some(ref path) = picked {
        log::info!("fs_pick_workspace_dir: {path}");
    }
    picked
}

/// 在资源管理器中打开备份目录。
#[tauri::command]
pub async fn fs_open_backups() -> Result<(), String> {
    let dir = backup::backup_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建备份目录失败: {e}"))?;
    open_dir(&dir)
}

/// 读取备份内容(P6 检查器 diff 视图;仅文本,截断 20 万字符)。
#[tauri::command]
pub async fn fs_backup_read(id: String) -> Result<String, String> {
    backup::read_payload(&id)
}

/// 在系统文件管理器中定位工作区内文件(P6 产物页签「定位目录」)。
#[tauri::command]
pub async fn fs_reveal(path: String, session_id: Option<String>) -> Result<(), String> {
    let root = text::root_for_session(session_id.as_deref())?;
    let abs = crate::fs::paths::resolve_guarded(&root, &path)?;
    if abs.is_dir() {
        return open_dir(&abs);
    }
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(format!("/select,{}", abs.display()))
            .spawn()
            .map_err(|e| format!("定位文件失败: {e}"))?;
        return Ok(());
    }
    // E3:macOS 用 `open -R` 让 Finder 选中该文件(而不是只打开父目录)
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("-R")
            .arg(&abs)
            .spawn()
            .map_err(|e| format!("定位文件失败: {e}"))?;
        return Ok(());
    }
    #[allow(unreachable_code)]
    open_dir(abs.parent().ok_or("无法定位父目录")?)
}

/// 用系统默认应用打开工作区内文件(P6 产物页签「在应用中打开」)。
#[tauri::command]
pub async fn fs_open(path: String, session_id: Option<String>) -> Result<(), String> {
    let root = text::root_for_session(session_id.as_deref())?;
    let abs = crate::fs::paths::resolve_guarded(&root, &path)?;
    if abs.is_dir() {
        return open_dir(&abs);
    }
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(&abs)
        .spawn()
        .map_err(|e| format!("打开文件失败: {e}"))?;
    Ok(())
}

/// 读取图片为 data URL(会话产物预览用):仅图片格式,且限制 8MB,
/// 避免把大文件编码后塞进前端导致内存膨胀。
#[tauri::command]
pub async fn fs_read_data_url(path: String, session_id: Option<String>) -> Result<String, String> {
    let root = text::root_for_session(session_id.as_deref())?;
    let abs = crate::fs::paths::resolve_guarded(&root, &path)?;
    let ext = abs
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        _ => return Err("该文件不是可预览的图片".into()),
    };
    let meta = std::fs::metadata(&abs).map_err(|e| format!("文件不存在:{e}"))?;
    if meta.len() > 8 * 1024 * 1024 {
        return Err("图片超过 8MB,请点击在文件夹中查看".into());
    }
    let bytes = std::fs::read(&abs).map_err(|e| format!("读取失败:{e}"))?;
    use base64::Engine as _;
    Ok(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    ))
}

fn open_dir(dir: &std::path::Path) -> Result<(), String> {
    if !dir.exists() {
        return Err(format!("目录不存在:{}", dir.display()));
    }
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(dir)
        .spawn()
        .map_err(|e| format!("打开目录失败: {e}"))?;
    Ok(())
}
