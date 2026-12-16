//! 状态岛窗口几何:位置、横排宽度、竖排停靠与透明边框余量。
//!
//! 横条和浮窗都在窗口内保留 2 CSS px 透明余量,胶囊边框与抗锯齿像素不再贴着
//! WebView 的物理裁切边。`BAR_W/BAR_H` 始终指可见内容尺寸,不是原生窗口尺寸。

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

/// 横条默认可见尺寸(CSS px)。
pub const BAR_W: f64 = 920.0;
pub const BAR_H: f64 = 44.0;
/// 横排可调宽度范围(CSS px)。
pub const BAR_MIN_W: f64 = 520.0;
pub const BAR_MAX_W: f64 = 1440.0;
/// 竖排(贴左/右屏边)时的可见尺寸。
pub const BAR_V_W: f64 = 44.0;
pub const BAR_V_H: f64 = 300.0;
/// 横条与卡片可见边缘之间的距离。
pub const GAP: f64 = 8.0;
/// 原生窗口四边的透明绘制余量,避免圆角、描边被硬裁。
pub const FRAME_PAD: f64 = 2.0;
/// 贴边判定阈值(物理像素)。
const EDGE: i32 = 28;

#[derive(Debug, Clone, Serialize)]
pub struct DockInfo {
    pub side: String,
    pub vertical: bool,
}

#[derive(Debug, Clone, Copy)]
struct Anchor {
    x: i32,
    y: i32,
    vertical: bool,
    width: f64,
}

static ANCHOR: Mutex<Option<Anchor>> = Mutex::new(None);

/// 持久化窗口位置与横排宽度;旧文件没有 width 时回退到 920。
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct SavedWin {
    x: i32,
    y: i32,
    vertical: bool,
    #[serde(default = "default_width")]
    width: f64,
}

fn default_width() -> f64 {
    BAR_W
}

fn normalize_width(width: f64) -> f64 {
    if width.is_finite() {
        width.clamp(BAR_MIN_W, BAR_MAX_W)
    } else {
        BAR_W
    }
}

fn win_file() -> PathBuf {
    crate::paths::data_dir().join("island_win.json")
}

fn load_saved() -> Option<SavedWin> {
    let text = std::fs::read_to_string(win_file()).ok()?;
    serde_json::from_str(&text).ok()
}

/// 建窗使用的初始位置、形态与横排宽度(物理位置 + CSS 宽度)。
pub fn saved_position() -> Option<(i32, i32, bool, f64)> {
    load_saved().map(|s| (s.x, s.y, s.vertical, normalize_width(s.width)))
}

/// 当前记住的横排宽度,竖排浮窗也按这个宽度展示。
pub fn current_width() -> f64 {
    ANCHOR
        .lock()
        .ok()
        .and_then(|a| *a)
        .map(|a| a.width)
        .or_else(|| saved_position().map(|s| s.3))
        .unwrap_or(BAR_W)
}

fn persist(a: Anchor) {
    let saved = SavedWin {
        x: a.x,
        y: a.y,
        vertical: a.vertical,
        width: normalize_width(a.width),
    };
    if let Ok(text) = serde_json::to_string(&saved) {
        let _ = std::fs::write(win_file(), text);
    }
}

/// 原生窗口尺寸 = 可见横条 + 四周透明余量。
pub fn bar_size(vertical: bool, width: f64) -> (f64, f64) {
    let pad = FRAME_PAD * 2.0;
    if vertical {
        (BAR_V_W + pad, BAR_V_H + pad)
    } else {
        (normalize_width(width) + pad, BAR_H + pad)
    }
}

fn clamp(v: i32, lo: i32, hi: i32) -> i32 {
    if hi < lo {
        return lo;
    }
    v.max(lo).min(hi)
}

fn work_area(w: &WebviewWindow) -> Option<(i32, i32, i32, i32)> {
    let monitor = w
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| w.primary_monitor().ok().flatten())?;
    let rect = monitor.work_area();
    Some((
        rect.position.x,
        rect.position.y,
        rect.size.width as i32,
        rect.size.height as i32,
    ))
}

fn docked_vertical(
    pos: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    work: (i32, i32, i32, i32),
) -> bool {
    let (mx, _my, mw, _mh) = work;
    pos.x <= mx + EDGE || pos.x + size.width as i32 >= mx + mw - EDGE
}

pub fn set_anchor(x: i32, y: i32, vertical: bool, width: f64) {
    if let Ok(mut guard) = ANCHOR.lock() {
        *guard = Some(Anchor {
            x,
            y,
            vertical,
            width: normalize_width(width),
        });
    }
}

fn window_of(app: &AppHandle) -> Result<WebviewWindow, String> {
    app.get_webview_window(super::island::ISLAND_LABEL)
        .ok_or_else(|| "状态岛窗口不存在".to_string())
}

/// 当前横条原生窗口矩形、工作区、是否竖排(物理像素)。
pub type Rect = (i32, i32, i32, i32);
pub fn bar_geometry(app: &AppHandle) -> Option<(Rect, Rect, bool)> {
    let w = app.get_webview_window(super::island::ISLAND_LABEL)?;
    let pos = w.outer_position().ok()?;
    let size = w.outer_size().ok()?;
    let work = work_area(&w)?;
    let vertical = docked_vertical(pos, size, work);
    Some((
        (pos.x, pos.y, size.width as i32, size.height as i32),
        work,
        vertical,
    ))
}

pub fn dock_info(app: &AppHandle) -> Result<DockInfo, String> {
    let w = window_of(app)?;
    let pos = w.outer_position().map_err(|e| e.to_string())?;
    let size = w.outer_size().map_err(|e| e.to_string())?;
    let work = work_area(&w).unwrap_or((0, 0, 1920, 1080));
    Ok(DockInfo {
        side: String::new(),
        vertical: docked_vertical(pos, size, work),
    })
}

/// 拖动结束:记录位置与停靠形态,并收紧到对应形态的横条尺寸。
pub fn capture(app: &AppHandle) -> Result<DockInfo, String> {
    super::island_popup::force_hide(app);
    let w = window_of(app)?;
    let pos = w.outer_position().map_err(|e| e.to_string())?;
    let size = w.outer_size().map_err(|e| e.to_string())?;
    let work = work_area(&w).unwrap_or((0, 0, 1920, 1080));
    let scale = w.scale_factor().map_err(|e| e.to_string())?;
    let vertical = docked_vertical(pos, size, work);
    let width = if vertical {
        current_width()
    } else {
        normalize_width(size.width as f64 / scale - FRAME_PAD * 2.0)
    };
    let (mx, my, mw, mh) = work;
    let (bw, bh) = bar_size(vertical, width);
    let ww = (bw * scale).round() as i32;
    let hh = (bh * scale).round() as i32;
    let x = clamp(pos.x, mx, mx + mw - ww);
    let y = clamp(pos.y, my, my + mh - hh);
    set_anchor(x, y, vertical, width);
    if let Ok(guard) = ANCHOR.lock()
        && let Some(anchor) = *guard
    {
        persist(anchor);
    }
    super::snap_guard::allow_resize_for(600);
    let _ = w.set_size(PhysicalSize::new(ww as u32, hh as u32));
    let _ = w.set_position(PhysicalPosition::new(x, y));
    Ok(DockInfo {
        side: String::new(),
        vertical,
    })
}

#[tauri::command]
pub fn island_capture(app: AppHandle) -> Result<DockInfo, String> {
    capture(&app)
}

#[tauri::command]
pub fn island_dock(app: AppHandle) -> Result<DockInfo, String> {
    dock_info(&app)
}

#[cfg(test)]
mod tests;
