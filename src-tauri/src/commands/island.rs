//! 桌面状态岛(S5):顶部 920×44 横向长条窗口 + 点击展开面板。
//!
//! 数据源:运行中任务数 / 待处理任务 / 文件中转(island_stash)/ 快捷方式(island_pins)
//! / 待决策数;任意变更后广播 `island://update`,前端状态岛据此实时刷新。
//! I5:`record_artifact` 在文件写盘成功后登记一条 kind=artifact 记忆条目并推送更新。
//!
//! 数据查询(统计 / 中转 / 快捷方式列表)拆在 `island_store`,控制本文件行数。

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Emitter, Manager, WebviewWindow, WebviewWindowBuilder};

use super::island_store::{self, IslandStats, PinItem, StashItem};
use crate::memory;

pub const ISLAND_LABEL: &str = "island";
const ISLAND_TITLE: &str = "myAgent · 状态岛";
/// 状态变化 / 产物写盘后广播给前端的事件名。
const UPDATE_EVENT: &str = "island://update";

/// 建表 DDL(V53 迁移引用,避免 schema 与命令两处漂移)。
pub(crate) const DDL: &str = r#"
CREATE TABLE IF NOT EXISTS island_stash (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT 'file',
    path TEXT NOT NULL,
    size INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    expires_at TEXT
);
CREATE TABLE IF NOT EXISTS island_pins (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    label TEXT NOT NULL,
    target TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT 'session',
    sort_order INTEGER NOT NULL DEFAULT 0
);
"#;

/// 状态岛是否「已打开」(显式记账,不依赖 is_visible,与 popout 同理)。
static ISLAND_OPEN: AtomicBool = AtomicBool::new(false);

// ==================== 窗口 ====================

/// 纯函数:把物理工作区换算成「顶部居中」的逻辑坐标(仅单测使用)。
#[cfg(test)]
fn top_center_in(
    work_x: i32,
    work_y: i32,
    work_w: u32,
    _work_h: u32,
    scale: f64,
    win_w: f64,
) -> (f64, f64) {
    let cx = (work_x as f64 + work_w as f64 / 2.0) / scale;
    let top = work_y as f64 / scale;
    (cx - win_w / 2.0, top)
}

/// 主屏工作区顶部居中的物理坐标(首次启动落点,后续沿用拖动记忆)。
fn default_origin(app: &AppHandle) -> (i32, i32) {
    let Some(monitor) = app.primary_monitor().ok().flatten() else {
        return (0, 0);
    };
    let work = monitor.work_area();
    let bar_w = (super::island_window::BAR_W * monitor.scale_factor()).round() as i32;
    let x = work.position.x + (work.size.width as i32 - bar_w) / 2;
    (x, work.position.y)
}

/// 构建状态岛窗口(默认隐藏,由 preload 在启动阶段调用)。
fn build_island(app: &AppHandle, visible: bool) -> Result<WebviewWindow, String> {
    let saved = super::island_window::saved_position();
    let (x, y, vertical, width) = saved.unwrap_or_else(|| {
        let (x, y) = default_origin(app);
        (x, y, false, super::island_window::BAR_W)
    });
    let (bw, bh) = super::island_window::bar_size(vertical, width);
    let builder = WebviewWindowBuilder::new(app, ISLAND_LABEL, tauri::WebviewUrl::default())
        .title(ISLAND_TITLE)
        .inner_size(bw, bh)
        // 最小尺寸压到 1×1:竖排侧边栏只有 44px 宽,不能被系统最小跟踪宽度撑大
        .min_inner_size(1.0, 1.0)
        // 右缘拖柄显式发起系统缩放;窗口背景已设为全透明,不会留下白块。
        .resizable(true)
        .maximizable(false)
        .decorations(false)
        // 透明只用于横条圆角(tray-menu 同款做法);窗口阴影关掉避免圆角外描边
        .transparent(true)
        // 未绘制的边距会露出窗口默认背景(白色),表现为圆角旁的白矩形;
        // 全透明背景让这些区域保持透出桌面。
        .background_color(tauri::window::Color(0, 0, 0, 0))
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(visible);
    let w = builder
        .build()
        .map_err(|e| format!("创建状态岛窗口失败: {e}"))?;
    // 与 popout 一致:装 Aero Snap 防护,防止拖到边缘被系统放大/分屏。
    super::snap_guard::install(&w);
    let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
    super::island_window::set_anchor(x, y, vertical, width);
    Ok(w)
}

/// 启动时预建隐藏的状态岛(不能在托盘/菜单回调里现场建,WebView2 会白屏)。
pub fn preload(app: &AppHandle) -> Result<(), String> {
    if app.get_webview_window(ISLAND_LABEL).is_some() {
        return Ok(());
    }
    build_island(app, false).map(|_| ())
}

/// 确保状态岛存在且可见:复位 → show → focus,并下发一次更新事件。
pub fn ensure_island(app: &AppHandle) -> Result<WebviewWindow, String> {
    // 状态岛会接管焦点；再次强制收起托盘菜单，避免菜单显示/隐藏跨线程时序造成残留。
    super::tray::hide_menu(app);
    let w = match app.get_webview_window(ISLAND_LABEL) {
        Some(w) => w,
        None => build_island(app, false)?,
    };
    if w.is_maximized().unwrap_or(false) {
        let _ = w.unmaximize();
    }
    let _ = w.set_skip_taskbar(true);
    let _ = w.show();
    let _ = w.unminimize();
    let _ = w.set_focus();
    ISLAND_OPEN.store(true, Ordering::Release);
    emit_update(app);
    Ok(w)
}

/// 隐藏状态岛(不销毁 Webview,保留状态,下次 show 直接恢复)。
pub fn hide_island(app: &AppHandle) {
    // 浮窗是独立窗口,横条隐藏时必须一起收起
    super::island_popup::force_hide(app);
    if let Some(w) = app.get_webview_window(ISLAND_LABEL) {
        let _ = w.hide();
    }
    ISLAND_OPEN.store(false, Ordering::Release);
}

/// 状态岛当前是否打开(以显隐记账为准)。
pub fn island_visible(app: &AppHandle) -> bool {
    app.get_webview_window(ISLAND_LABEL).is_some() && ISLAND_OPEN.load(Ordering::Acquire)
}

// ==================== 事件推送 ====================

/// 广播最新统计给所有窗口(状态岛据此刷新横条)。
///
/// 除中转/快捷方式变更外,任务与决策的写入点也调用本函数,
/// 让横条上的「运行中/待办/待决策」计数实时跟随,无需等轮询。
pub(crate) fn emit_update(app: &AppHandle) {
    let stats = match island_store::lock() {
        Ok(c) => island_store::query_stats(&c),
        Err(_) => return,
    };
    let _ = app.emit(UPDATE_EVENT, stats);
}

// ==================== I5 产物登记 ====================

/// 文件写盘成功后调用:登记一条 kind=artifact 记忆条目(失败只告警,不影响写盘),
/// 再推送一次 `island://update`,让状态岛横条反映最新产物。
pub fn record_artifact(app: &AppHandle, path: &str, bytes: u64, session_id: Option<&str>) {
    if let Some(sid) = session_id.filter(|s| !s.is_empty()) {
        let input = memory::entries::EntryInput {
            scope: "session".to_string(),
            owner_id: sid.to_string(),
            kind: "artifact".to_string(),
            title: path.to_string(),
            content: format!("产物已写盘: {path} ({bytes} 字节)"),
            source: "island".to_string(),
            status: Some("active".to_string()),
            pinned: false,
            confidence: 1.0,
            source_session: Some(sid.to_string()),
            source_msg_id: None,
        };
        let res = island_store::lock().and_then(|c| memory::entries::create(&c, input));
        if let Err(e) = res {
            log::warn!("[island] 产物登记失败: {e}");
        }
    }
    emit_update(app);
}

// ==================== IPC 命令 ====================

/// 切换状态岛显隐,返回切换后的可见状态。
#[tauri::command]
pub fn toggle_island(app: AppHandle) -> Result<bool, String> {
    if island_visible(&app) {
        hide_island(&app);
        Ok(false)
    } else {
        let w = ensure_island(&app)?;
        Ok(w.is_visible().unwrap_or(false))
    }
}

/// 前端查询:状态岛当前是否已展示(补事件早于监听的竞态)。
#[tauri::command]
pub fn island_state(app: AppHandle) -> bool {
    island_visible(&app)
}

/// 拉取横条聚合数据(前端首次挂载 / 轮询兜底用)。
#[tauri::command]
pub fn island_stats(app: AppHandle) -> Result<IslandStats, String> {
    let c = island_store::lock()?;
    let pruned = super::island_files::prune_missing(&c);
    let stats = island_store::query_stats(&c);
    drop(c);
    if pruned > 0 {
        emit_update(&app);
    }
    Ok(stats)
}

#[tauri::command]
pub fn island_stash_list(app: AppHandle) -> Result<Vec<StashItem>, String> {
    let c = island_store::lock()?;
    let pruned = super::island_files::prune_missing(&c);
    let items = island_store::list_stash(&c)?;
    drop(c);
    if pruned > 0 {
        emit_update(&app);
    }
    Ok(items)
}

#[tauri::command]
pub fn island_pins_list() -> Result<Vec<PinItem>, String> {
    let c = island_store::lock()?;
    island_store::list_pins(&c)
}

#[tauri::command]
pub fn island_pins_add(
    app: AppHandle,
    label: String,
    target: String,
    kind: String,
) -> Result<i64, String> {
    let id = {
        let c = island_store::lock()?;
        let next = c
            .query_row(
                "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM island_pins",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0);
        c.execute(
            "INSERT INTO island_pins (label, target, kind, sort_order) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![label, target, kind, next],
        )
        .map_err(|e| format!("快捷方式写入失败: {e}"))?;
        c.last_insert_rowid()
    };
    emit_update(&app);
    Ok(id)
}

#[tauri::command]
pub fn island_pins_remove(app: AppHandle, id: i64) -> Result<(), String> {
    {
        let c = island_store::lock()?;
        c.execute("DELETE FROM island_pins WHERE id = ?1", [id])
            .map_err(|e| format!("快捷方式删除失败: {e}"))?;
    }
    emit_update(&app);
    Ok(())
}

#[tauri::command]
pub fn island_pins_reorder(app: AppHandle, id: i64, sort_order: i64) -> Result<(), String> {
    {
        let c = island_store::lock()?;
        c.execute(
            "UPDATE island_pins SET sort_order = ?1 WHERE id = ?2",
            rusqlite::params![sort_order, id],
        )
        .map_err(|e| format!("快捷方式排序失败: {e}"))?;
    }
    emit_update(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::top_center_in;

    /// 主屏 1920×1080、100% 缩放:920 宽条应水平居中、顶部贴工作区上沿。
    #[test]
    fn bar_is_top_centered() {
        let (x, y) = top_center_in(0, 0, 1920, 1040, 1.0, 920.0);
        assert!((x - 500.0).abs() < 0.01, "x = {x}");
        assert!((y - 0.0).abs() < 0.01, "y = {y}");
    }

    /// 150% 缩放:逻辑坐标需除以 scale,仍居中(cx=960/1.5=640,x=640-460=180)。
    #[test]
    fn bar_respects_scale_factor() {
        let (x, y) = top_center_in(0, 0, 1920, 1040, 1.5, 920.0);
        assert!((x - 180.0).abs() < 0.01, "x = {x}");
        assert!((y - 0.0).abs() < 0.01, "y = {y}");
    }
}
