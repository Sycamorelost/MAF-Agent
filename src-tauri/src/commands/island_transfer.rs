//! 状态岛中转站的产物操作:打开副本 / 定位 / 另存为·转移出站 / 移除 / 清空。
//!
//! 与 `island_files`(入库)成对:这里所有动作都只作用于中转目录里的副本,
//! 源文件始终保持不动。

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use super::island_files::{delete_copy, stash_dir, unique_path};
use super::island_store;

/// 取一条中转记录的 (名称, 副本路径, 源路径)。
fn row_of(conn: &Connection, id: i64) -> Result<(String, String, String), String> {
    conn.query_row(
        "SELECT name, path, source_path FROM island_stash WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .map_err(|_| "中转记录不存在或已被移除".to_string())
}

/// 用系统默认关联程序打开文件(Windows 走 `cmd /C start` 以支持带空格路径)。
fn open_with_default(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("文件不存在:{}", path.display()));
    }
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(path)
            .spawn()
            .map_err(|e| format!("打开文件失败: {e}"))?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("打开文件失败: {e}"))?;
        return Ok(());
    }
    #[allow(unreachable_code)]
    std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map_err(|e| format!("打开文件失败: {e}"))?;
    Ok(())
}

/// 在资源管理器中选中副本。
fn reveal(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("文件不存在:{}", path.display()));
    }
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn()
            .map_err(|e| format!("定位文件失败: {e}"))?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-R", &path.display().to_string()])
            .spawn()
            .map_err(|e| format!("定位文件失败: {e}"))?;
        return Ok(());
    }
    #[allow(unreachable_code)]
    std::process::Command::new("xdg-open")
        .arg(path.parent().unwrap_or(path))
        .spawn()
        .map_err(|e| format!("定位文件失败: {e}"))?;
    Ok(())
}

/// 用系统默认程序打开中转副本。
#[tauri::command]
pub fn island_stash_open(id: i64) -> Result<(), String> {
    let conn = island_store::lock()?;
    let (_, copy, _) = row_of(&conn, id)?;
    drop(conn);
    open_with_default(Path::new(&copy))
}

/// 在资源管理器中定位中转副本。
#[tauri::command]
pub fn island_stash_reveal(id: i64) -> Result<(), String> {
    let conn = island_store::lock()?;
    let (_, copy, _) = row_of(&conn, id)?;
    drop(conn);
    reveal(Path::new(&copy))
}

/// 在资源管理器中定位原始文件(源文件不受站内操作影响)。
#[tauri::command]
pub fn island_stash_reveal_source(id: i64) -> Result<(), String> {
    let conn = island_store::lock()?;
    let (_, _, source) = row_of(&conn, id)?;
    drop(conn);
    if source.trim().is_empty() {
        return Err("未记录源文件位置".into());
    }
    reveal(Path::new(&source))
}

/// 打开中转站专用文件夹(查看所有托管副本)。
#[tauri::command]
pub fn island_open_stash_dir() -> Result<(), String> {
    let dir = stash_dir()?;
    #[cfg(windows)]
    std::process::Command::new("explorer")
        .arg(&dir)
        .spawn()
        .map_err(|e| format!("打开中转目录失败: {e}"))?;
    #[cfg(not(windows))]
    std::process::Command::new("xdg-open")
        .arg(&dir)
        .spawn()
        .map_err(|e| format!("打开中转目录失败: {e}"))?;
    Ok(())
}

/// 另存副本到用户选定位置;`move_out=true` 表示转移出站(成功后从站内移除)。
///
/// 返回实际写入路径;用户取消返回 None。
#[tauri::command]
pub async fn island_stash_export(
    app: AppHandle,
    id: i64,
    move_out: bool,
) -> Result<Option<String>, String> {
    let (name, copy, _) = {
        let conn = island_store::lock()?;
        row_of(&conn, id)?
    };
    let src = PathBuf::from(&copy);
    if !src.exists() {
        return Err("副本已不存在,请从站内移除后重新拖入".into());
    }
    let picker = {
        let app = app.clone();
        let name = name.clone();
        move || {
            app.dialog()
                .file()
                .set_title(if move_out {
                    "转移出中转站"
                } else {
                    "另存副本"
                })
                .set_file_name(name)
                .blocking_save_file()
                .and_then(|p| p.into_path().ok())
        }
    };
    let Some(dest) = tauri::async_runtime::spawn_blocking(picker)
        .await
        .map_err(|e| format!("打开保存对话框失败: {e}"))?
    else {
        return Ok(None);
    };
    if dest != src {
        std::fs::copy(&src, &dest).map_err(|e| format!("写出副本失败: {e}"))?;
    }
    if move_out {
        delete_copy(&copy);
        {
            let conn = island_store::lock()?;
            let _ = conn.execute("DELETE FROM island_stash WHERE id = ?1", [id]);
        }
        super::island::emit_update(&app);
    }
    Ok(Some(dest.display().to_string()))
}

/// 把副本复制到目标目录(同名自动加序号)并从站内删除记录。
///
/// 拆成纯 I/O 函数便于单测:命令层只负责解析桌面目录与广播刷新。
pub fn transfer_out(desktop: &Path, copy: &str, name: &str) -> Result<PathBuf, String> {
    let src = PathBuf::from(copy);
    if !src.exists() {
        return Err("副本已不存在,请从站内移除后重新拖入".into());
    }
    std::fs::create_dir_all(desktop).ok();
    let dest = unique_path(desktop, name);
    std::fs::copy(&src, &dest).map_err(|e| format!("移到桌面失败: {e}"))?;
    delete_copy(copy);
    Ok(dest)
}

/// 拖出窗口的默认去向:直接移到桌面(无二次确认),并从中转站移除。
///
/// 返回最终落地路径。桌面用 Tauri 的 known folder 解析,兼容 OneDrive 重定向。
#[tauri::command]
pub fn island_stash_eject(app: AppHandle, id: i64) -> Result<String, String> {
    let (name, copy, _) = {
        let conn = island_store::lock()?;
        row_of(&conn, id)?
    };
    let desktop = app
        .path()
        .desktop_dir()
        .map_err(|e| format!("无法定位桌面目录: {e}"))?;
    let dest = transfer_out(&desktop, &copy, &name)?;
    {
        let conn = island_store::lock()?;
        let _ = conn.execute("DELETE FROM island_stash WHERE id = ?1", [id]);
    }
    super::island::emit_update(&app);
    Ok(dest.display().to_string())
}

/// 拖出到任意目标:发起系统级拖放,落点由用户自己决定。
///
/// 返回后前端无需刷新:真正放下时后端会删除记录并广播 `island://update`。
#[tauri::command]
pub fn island_stash_drag(app: AppHandle, id: i64) -> Result<(), String> {
    let pruned = {
        let conn = island_store::lock()?;
        super::island_files::prune_missing(&conn)
    };
    if pruned > 0 {
        super::island::emit_update(&app);
    }
    let copy = {
        let conn = island_store::lock()?;
        row_of(&conn, id)?.1
    };
    if !Path::new(&copy).exists() {
        return Err("副本已不存在,请从站内移除后重新拖入".into());
    }
    super::island_drag::drag_out(&app, id, copy);
    Ok(())
}

/// 从站内移除:删除副本 + 记录(源文件不受影响)。
#[tauri::command]
pub fn island_stash_remove(app: AppHandle, id: i64) -> Result<(), String> {
    {
        let conn = island_store::lock()?;
        if let Ok((_, copy, _)) = row_of(&conn, id) {
            delete_copy(&copy);
        }
        conn.execute("DELETE FROM island_stash WHERE id = ?1", [id])
            .map_err(|e| format!("中转删除失败: {e}"))?;
    }
    super::island::emit_update(&app);
    Ok(())
}

/// 清空中转站:删除全部副本与记录(源文件不受影响)。
#[tauri::command]
pub fn island_stash_clear(app: AppHandle) -> Result<(), String> {
    let copies: Vec<String> = {
        let conn = island_store::lock()?;
        let mut st = conn
            .prepare("SELECT path FROM island_stash")
            .map_err(|e| format!("中转列表读取失败: {e}"))?;
        let rows = st
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| format!("中转列表读取失败: {e}"))?;
        rows.filter_map(|r| r.ok()).collect()
    };
    for c in copies {
        delete_copy(&c);
    }
    {
        let conn = island_store::lock()?;
        conn.execute("DELETE FROM island_stash", [])
            .map_err(|e| format!("清空中转站失败: {e}"))?;
    }
    super::island::emit_update(&app);
    Ok(())
}

/// 打开一条快捷方式:会话 → 显示主窗并导航;网址 → 默认浏览器;路径 → 默认程序。
#[tauri::command]
pub fn island_pin_open(app: AppHandle, id: i64) -> Result<(), String> {
    let (target, kind) = {
        let conn = island_store::lock()?;
        conn.query_row(
            "SELECT target, kind FROM island_pins WHERE id = ?1",
            [id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .map_err(|_| "快捷方式不存在或已被移除".to_string())?
    };
    match kind.as_str() {
        "session" => super::island_actions::island_open_session(app, target),
        "url" => open_url(&target),
        _ => open_with_default(Path::new(&target)),
    }
}

/// 用默认浏览器打开网址(只接受 http/https)。
fn open_url(url: &str) -> Result<(), String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("只支持 http/https 网址".to_string());
    }
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(url)
            .spawn()
            .map_err(|e| format!("打开网址失败: {e}"))?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("打开网址失败: {e}"))?;
        return Ok(());
    }
    #[allow(unreachable_code)]
    std::process::Command::new("xdg-open")
        .arg(url)
        .spawn()
        .map_err(|e| format!("打开网址失败: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{open_with_default, transfer_out};
    use std::path::Path;

    /// 文件不存在时应给出清晰错误,而不是静默失败。
    #[test]
    fn open_rejects_missing_file() {
        let err = open_with_default(Path::new("D:/e2e-island-not-exists.txt")).unwrap_err();
        assert!(err.contains("文件不存在"), "{err}");
    }

    /// 拖出窗口:副本复制到目标目录,同名自动加序号,源副本内容保持一致。
    #[test]
    fn transfer_out_copies_and_avoids_overwrite() {
        let root = std::env::temp_dir().join("e2e-island-transfer");
        let _ = std::fs::remove_dir_all(&root);
        let src_dir = root.join("stash");
        let dest_dir = root.join("desktop");
        std::fs::create_dir_all(&src_dir).unwrap();
        std::fs::create_dir_all(&dest_dir).unwrap();
        let copy = src_dir.join("a.txt");
        std::fs::write(&copy, b"hello island").unwrap();
        std::fs::write(dest_dir.join("a.txt"), b"old").unwrap();

        let dest = transfer_out(&dest_dir, &copy.display().to_string(), "a.txt").unwrap();
        assert_eq!(dest.file_name().unwrap().to_str().unwrap(), "a-1.txt");
        assert_eq!(std::fs::read(&dest).unwrap(), b"hello island");
        // 旧文件不被覆盖
        assert_eq!(std::fs::read(dest_dir.join("a.txt")).unwrap(), b"old");

        // 副本不存在时报错(提示用户先移除记录)
        let err = transfer_out(&dest_dir, "D:/e2e-island-missing.txt", "x.txt").unwrap_err();
        assert!(err.contains("副本已不存在"), "{err}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
