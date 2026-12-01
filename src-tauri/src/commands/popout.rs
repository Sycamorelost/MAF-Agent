//! 小窗 Popout 命令:创建/切换/关闭独立小窗。
//!
//! 小窗用途:
//! - 系统托盘双击唤起的悬浮对话入口
//! - 与主窗口共用一套后端(SQLite / MCP / provider / stream 全复用)
//! - 小窗创建的新会话自动同步到主窗口记录(同一 DB)
//!
//! 窗口在创建时就由 Rust 端算好目标显示器工作区右下角坐标,首帧即落在正确位置,
//! 不存在「先居中、再由前端调整」的跳位。

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Emitter, Manager, WebviewWindow, WebviewWindowBuilder};

const POPOUT_LABEL: &str = "popout";
/// 小窗窗口标题(唯一,供 set_popout_alpha 的 EnumWindows 精确匹配 HWND 用)。
const POPOUT_TITLE: &str = "myAgent · 小窗";
/// 小窗首次展示时广播给前端:预建时页面一直挂着等待,收到后开始建会话。
const OPENED_EVENT: &str = "popout_shown";
/// 小窗默认逻辑尺寸(与 inner_size 保持一致)
const POPOUT_W: f64 = 340.0;
const POPOUT_H: f64 = 420.0;
/// 距工作区右/下边缘的留白
const POPOUT_PAD: f64 = 12.0;

/// 小窗是否处于「已打开」状态(以本标记为准,不再依赖 `is_visible()`)。
///
/// 双击 / 最小化 / 系统级隐藏后 `is_visible()` 可能残留为 true,导致
/// `ensure_popout` 认为「已经可见」只做 show,而用户眼前什么都没有——
/// 表现为「小窗关掉后再也打不开」。显隐都由这里显式记账,状态永远自洽。
static POPOUT_OPEN: AtomicBool = AtomicBool::new(false);

/// 纯函数:把物理工作区换算成「窗口右下角落位」的逻辑坐标。
/// work_area 为物理像素且已排除任务栏,统一除以显示器 scale_factor 转为逻辑像素。
// 纯几何换算,入参取自 work_area/窗口尺寸的独立字段,拆结构体反而增加调用噪音
#[allow(clippy::too_many_arguments)]
fn bottom_right_in(
    work_x: i32,
    work_y: i32,
    work_w: u32,
    work_h: u32,
    scale: f64,
    win_w: f64,
    win_h: f64,
    pad: f64,
) -> (f64, f64) {
    let right = (work_x as f64 + work_w as f64) / scale;
    let bottom = (work_y as f64 + work_h as f64) / scale;
    (right - win_w - pad, bottom - win_h - pad)
}

/// 首次创建用的锚点:优先光标所在显示器,拿不到再回退主屏。
fn anchor_bottom_right(app: &AppHandle, win_w: f64, win_h: f64) -> Option<(f64, f64)> {
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())?;
    let work = monitor.work_area();
    Some(bottom_right_in(
        work.position.x,
        work.position.y,
        work.size.width,
        work.size.height,
        monitor.scale_factor(),
        win_w,
        win_h,
        POPOUT_PAD,
    ))
}

/// 构建小窗窗口(默认隐藏,由 `preload` 在启动阶段调用)。
fn build_popout(app: &AppHandle, visible: bool) -> Result<WebviewWindow, String> {
    let mut builder = WebviewWindowBuilder::new(app, POPOUT_LABEL, tauri::WebviewUrl::default())
        .title(POPOUT_TITLE)
        // 默认最窄尺寸（右下角贴任务栏出现时看起来像个迷你气泡）
        .inner_size(POPOUT_W, POPOUT_H)
        .min_inner_size(320.0, 360.0)
        .max_inner_size(520.0, 720.0)
        // 手动拖边缩放:无边框 + resizable 时,tao 自己在 WM_NCHITTEST 里
        // 算四边/四角的缩放热区,所以边框不可见但四个边都能拖。
        .resizable(true)
        // 但禁止最大化:双击标题栏 / Win+↑ 都不会把迷你小窗变成整屏。
        .maximizable(false)
        .decorations(false)
        .transparent(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(visible);
    // 构建前就给出右下角坐标:窗口首次显示即在目标位置,没有居中帧。
    // 仅在完全拿不到屏幕信息时才退回居中。
    builder = match anchor_bottom_right(app, POPOUT_W, POPOUT_H) {
        Some((x, y)) => builder.position(x, y),
        None => builder.center(),
    };
    builder
        .build()
        .map_err(|e| format!("创建 popout 窗口失败:{e}"))
        .inspect(|w| {
            // 兜底:标题栏用系统原生拖动(零延迟),万一 Windows 仍把拖到边缘当成 Snap,
            // 钩子会在「拖动中」把尺寸变化丢掉;拖边缩放走 HTLEFT/HTRIGHT,不受影响。
            super::snap_guard::install(w);
        })
}

/// 启动时预建隐藏的小窗。
///
/// 不能在托盘事件回调里现场创建:WebView2 在托盘回调的执行上下文里初始化不完整
/// (顶层窗口在、渲染子窗口始终隐藏且没有 RenderWidgetHost,页面根本没加载),
/// 表现为弹出纯白窗口并卡死。与 tray-menu 一样改到 setup 阶段建,点击时只 show。
pub fn preload(app: &AppHandle) -> Result<(), String> {
    if app.get_webview_window(POPOUT_LABEL).is_some() {
        return Ok(());
    }
    build_popout(app, false).map(|_| ())
}

/// 确保 popout 窗口存在且 visible。已存在则复位尺寸状态 → show → focus。
///
/// 小窗可能被最小化 / 最大化 / 由系统隐藏过,重开时统一复位,
/// 保证「关了还能再打开」,且打开后一定是那个小小的浮动窗。
pub fn ensure_popout(app: &AppHandle) -> Result<WebviewWindow, String> {
    let w = match app.get_webview_window(POPOUT_LABEL) {
        Some(w) => w,
        // 兜底:窗口被销毁(WebView2 崩溃等)时按同一套参数重建
        None => build_popout(app, false)?,
    };
    if w.is_maximized().unwrap_or(false) {
        let _ = w.unmaximize();
    }
    let _ = w.set_skip_taskbar(true);
    let _ = w.show();
    let _ = w.unminimize();
    let _ = w.set_focus();
    POPOUT_OPEN.store(true, Ordering::Release);
    // 页面可能刚重建、或监听建立晚于本次 show,这里无条件下发一次(前端幂等)。
    let _ = w.emit(OPENED_EVENT, ());
    Ok(w)
}

/// 关闭(隐藏)popout,不销毁 Webview(保留状态,下次 show 直接恢复)。
pub fn hide_popout(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(POPOUT_LABEL) {
        let _ = w.hide();
    }
    POPOUT_OPEN.store(false, Ordering::Release);
}

/// 状态查询:popout 当前是否打开(以显隐记账为准,窗口不存在即为关)。
pub fn popout_visible(app: &AppHandle) -> bool {
    app.get_webview_window(POPOUT_LABEL).is_some() && POPOUT_OPEN.load(Ordering::Acquire)
}

// ---------- IPC 命令 ----------

/// 托盘双击 / 主窗口按钮调用:toggle popout 显隐。
#[tauri::command]
pub fn toggle_popout(app: AppHandle) -> Result<bool, String> {
    if popout_visible(&app) {
        hide_popout(&app);
        Ok(false)
    } else {
        let w = ensure_popout(&app)?;
        Ok(w.is_visible().unwrap_or(false))
    }
}

/// 前端查询:小窗当前是否已展示。
/// 用于补「展示事件早于监听建立」(启动后立刻双击托盘)的竞态。
#[tauri::command]
pub fn popout_open_state(app: AppHandle) -> bool {
    popout_visible(&app)
}

/// 前端调整 popout 位置(load 后算好右下角再调)。
#[tauri::command]
pub fn move_popout(app: AppHandle, x: f64, y: f64) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(POPOUT_LABEL) {
        use tauri::Position;
        let _ = w.set_position(Position::Logical(tauri::LogicalPosition { x, y }));
    }
    Ok(())
}

/// 把 popout 锚定到主屏工作区右下角(紧贴任务栏上方,12px 边距)。
/// 自动读取 Monitor::work_area,排除任务栏占的空间。
#[tauri::command]
pub fn dock_popout(app: AppHandle) -> Result<(), String> {
    let Some(w) = app.get_webview_window(POPOUT_LABEL) else {
        return Err("popout 窗口不存在".into());
    };
    let monitor = w
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten())
        .ok_or_else(|| "拿不到屏幕信息".to_string())?;

    // work_area: PhysicalRect { position: (x,y), size: (w,h) } —— 已排除任务栏
    let work = monitor.work_area();
    let scale = monitor.scale_factor();
    let win = w.inner_size().unwrap_or(tauri::PhysicalSize {
        width: (POPOUT_W * scale) as u32,
        height: (POPOUT_H * scale) as u32,
    });
    let (x, y) = bottom_right_in(
        work.position.x,
        work.position.y,
        work.size.width,
        work.size.height,
        scale,
        win.width as f64 / scale,
        win.height as f64 / scale,
        POPOUT_PAD,
    );

    use tauri::Position;
    let _ = w.set_position(Position::Logical(tauri::LogicalPosition { x, y }));
    Ok(())
}

/// 供托盘事件直接调用(不走 IPC):左键单击主窗口图标、双击切 popout。
pub fn toggle_popout_from_tray(app: &AppHandle) {
    if popout_visible(app) {
        hide_popout(app);
    } else {
        let _ = ensure_popout(app);
    }
}

/// 托盘双击:只打开(显示并聚焦)小窗,不做隐藏切换。
pub fn show_popout_from_tray(app: &AppHandle) {
    let _ = ensure_popout(app);
}

// ---------- 窗口透明度(Windows 分层窗口 API) ----------

/// 设置小窗整体透明度:0 = 全透明,100 = 完全不透明。
///
/// Windows 不支持 Webview 原生 alpha 通道(Tauri 的 transparent / setBackgroundColor alpha
/// 都被忽略),所以走分层窗口 API:给 EXSTYLE 加 WS_EX_LAYERED,再 SetLayeredWindowAttributes
/// 按 byte(0..=255)做 alpha blend。
///
/// HWND 直接取 `app.get_webview_window(POPOUT_LABEL).hwnd()`,不再枚举 title 匹配。
#[cfg(windows)]
#[tauri::command]
pub fn set_popout_alpha(app: AppHandle, alpha_pct: u8) -> Result<(), String> {
    use windows::Win32::Foundation::{COLORREF, HWND};
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongW, LWA_ALPHA, SetLayeredWindowAttributes, SetWindowLongW,
        WS_EX_LAYERED,
    };
    let w = app
        .get_webview_window(POPOUT_LABEL)
        .ok_or_else(|| "popout 窗口未创建".to_string())?;
    let hwnd: HWND = w.hwnd().map_err(|e| format!("取 HWND 失败: {e}"))?;
    let alpha = (alpha_pct as u32).clamp(0, 100) * 255 / 100;
    unsafe {
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as i32);
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha as u8, LWA_ALPHA);
    }
    Ok(())
}

#[cfg(not(windows))]
#[tauri::command]
pub fn set_popout_alpha(_app: AppHandle, _alpha_pct: u8) -> Result<(), String> {
    Ok(()) // macOS / Linux 暂无,静默忽略
}

#[cfg(test)]
mod tests {
    use super::bottom_right_in;

    /// 主屏 1920×1080、任务栏 40px、150% 缩放:窗口应贴在工作区右下角。
    #[test]
    fn anchor_matches_scaled_work_area() {
        let (x, y) = bottom_right_in(0, 0, 1920, 1040, 1.5, 340.0, 420.0, 12.0);
        assert!((x - 928.0).abs() < 0.01, "x = {x}");
        assert!((y - 261.333).abs() < 0.01, "y = {y}");
    }

    /// 副屏工作区原点是 (1920, 0)、100% 缩放:位置必须叠加显示器原点。
    #[test]
    fn anchor_respects_secondary_monitor_origin() {
        let (x, y) = bottom_right_in(1920, 0, 1920, 1040, 1.0, 340.0, 420.0, 12.0);
        assert!((x - 3488.0).abs() < 0.01, "x = {x}");
        assert!((y - 608.0).abs() < 0.01, "y = {y}");
    }

    /// 主屏左侧的显示器(负原点):换算后仍落在该屏右下角。
    #[test]
    fn anchor_handles_negative_origin() {
        let (x, y) = bottom_right_in(-1920, 0, 1920, 1040, 1.0, 340.0, 420.0, 12.0);
        assert!((x + 352.0).abs() < 0.01, "x = {x}");
        assert!((y - 608.0).abs() < 0.01, "y = {y}");
    }
}
