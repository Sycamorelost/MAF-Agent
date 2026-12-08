//! 会话级覆盖值:工作台模式 / 权限档 / 运行模式(V50 拆出)。
//!
//! 这些值都是「inherit 或显式值」的小枚举,读写互不依赖;
//! 放在独立模块避免 `sessions.rs` 继续膨胀(体积守卫 ≤400 行)。

use super::sessions::{self, SessionRow};

/// 合法的工作台模式覆盖值(V24 / D16)。
pub const WORKBENCH_MODES: [&str; 3] = ["inherit", "chat", "work"];

/// 更新会话级工作台模式覆盖(V24 / D16):inherit / chat / work。非法值报错。
pub fn set_workbench_mode(id: &str, mode: &str) -> Result<(), String> {
    if !WORKBENCH_MODES.contains(&mode) {
        return Err(format!(
            "invalid workbench_mode: {mode}(可选:{})",
            WORKBENCH_MODES.join("/")
        ));
    }
    let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE sessions SET workbench_mode=?1 WHERE id=?2",
        rusqlite::params![mode, id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// 合法的权限档覆盖值(V25 / D11):inherit = 跟随全局 mcp-approval.json。
pub const PERMISSION_MODES: [&str; 4] = ["inherit", "ask", "workspace", "full"];

/// 更新会话级权限档覆盖(V25 / D11)。非法值报错。
pub fn set_permission_mode(id: &str, mode: &str) -> Result<(), String> {
    if !PERMISSION_MODES.contains(&mode) {
        return Err(format!(
            "invalid permission_mode: {mode}(可选:{})",
            PERMISSION_MODES.join("/")
        ));
    }
    let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE sessions SET permission_mode=?1 WHERE id=?2",
        rusqlite::params![mode, id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// 合法的运行模式(V50):chat = 不接触本机;task = 全量能力。
pub const MODES: [&str; 2] = ["chat", "task"];

/// 更新会话运行模式(V50)。非法值报错。
pub fn set_mode(id: &str, mode: &str) -> Result<(), String> {
    if !MODES.contains(&mode) {
        return Err(format!("invalid mode: {mode}(可选:{})", MODES.join("/")));
    }
    let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE sessions SET mode=?1, updated=?2 WHERE id=?3",
        rusqlite::params![mode, chrono::Local::now().to_rfc3339(), id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// 请求携带的模式写入会话(仅当显式传值且与现值不同)。写库失败不影响本轮生成。
pub fn apply_mode(id: &str, mode: Option<&str>) {
    let Some(mode) = mode.map(str::trim).filter(|m| MODES.contains(m)) else {
        return;
    };
    let Ok(Some(current)) = sessions::get(id) else {
        return;
    };
    if current.mode == mode {
        return;
    }
    let _ = set_mode(id, mode);
}

/// 会话是否绑定了有效工作区(项目目录存在)。
fn has_workspace(s: &SessionRow) -> bool {
    s.project_id
        .as_deref()
        .filter(|p| !p.is_empty())
        .and_then(|pid| crate::db::projects::get(pid).ok().flatten())
        .is_some_and(|p| std::path::Path::new(&p.path).is_dir())
}

/// 会话生效的运行模式:显式值优先,空值按工作区推断(有 → task,无 → chat)。
/// 会话不存在或读取失败时返回 task,保持历史全量能力不被静默收窄。
pub fn resolve_mode(id: Option<&str>) -> &'static str {
    let Some(sid) = id.filter(|s| !s.trim().is_empty()) else {
        return "task";
    };
    // 库未初始化(启动早期/测试环境)按 task 处理,避免读取时 panic 收窄能力
    if !crate::db::is_initialized() {
        return "task";
    }
    let Ok(Some(s)) = sessions::get(sid) else {
        return "task";
    };
    match s.mode.as_str() {
        "chat" => "chat",
        "task" => "task",
        _ if has_workspace(&s) => "task",
        _ => "chat",
    }
}
