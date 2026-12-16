//! 状态岛的独立浮窗(中转 / 快捷 / 待办)。
//!
//! 与托盘菜单同一套模式:一个无边框透明窗口按需显示,内容按「当前类别」切换。
//! 横条窗口尺寸恒定,浮窗自己决定大小,所以横条永远不会因为开合而变形或被裁。
//!
//! 定位:横排时贴横条下方(放不下改上方);竖排侧边栏时贴左侧或右侧。
//! 一次只显示一个类别,切换类别只是换内容与尺寸,不新建窗口。

use std::sync::Mutex;

use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

/// 浮窗 label(前端 App.tsx 按此分支渲染)。
pub const POPUP_LABEL: &str = "island-popup";
/// 浮窗与横条之间的间距(逻辑像素),与几何模块共用。
const GAP: f64 = super::island_window::GAP;
/// 当前显示的类别(空 = 收起)。
static CURRENT: Mutex<Option<&'static str>> = Mutex::new(None);
/// 上次真正应用过的窗口矩形(物理像素),用于跳过重复的尺寸/位置操作。
static LAST: Mutex<Option<(i32, i32, u32, u32)>> = Mutex::new(None);

/// 各类别记住的内容高度(CSS px):0 = 本次运行还没量过,首次打开先用小高度。
static HEIGHTS: Mutex<[f64; 3]> = Mutex::new([0.0; 3]);

/// 类别 → 缓存下标;未知类别返回 None。
fn idx(kind: &str) -> Option<usize> {
    match kind {
        "stash" => Some(0),
        "pins" => Some(1),
        "tasks" => Some(2),
        _ => None,
    }
}

fn ensure_window(app: &AppHandle) -> Result<WebviewWindow, String> {
    if let Some(w) = app.get_webview_window(POPUP_LABEL) {
        return Ok(w);
    }
    WebviewWindowBuilder::new(app, POPUP_LABEL, WebviewUrl::default())
        .title(POPUP_LABEL)
        .inner_size(360.0, 320.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .transparent(true)
        .background_color(tauri::window::Color(0, 0, 0, 0))
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .focused(false)
        .build()
        .map_err(|e| format!("创建状态岛浮窗失败: {e}"))
}

/// 启动阶段预建隐藏的浮窗。
///
/// 必须与状态岛 / 小窗一样在 setup 里建:在命令线程里现场建窗口会等主线程
/// 建窗回执,而命令线程本身又阻塞等待,直接死锁(实测点击无任何反应)。
pub fn preload(app: &AppHandle) -> Result<(), String> {
    ensure_window(app).map(|_| ())
}

/// 纯函数:按横条矩形算浮窗落点(物理像素)。
///
/// `bar` = (x, y, w, h);`vertical` = 横条是否竖排;`size` = 浮窗物理宽高。
/// 返回 (x, y, 方位)。方位用于前端决定卡片圆角朝向(below/above/left/right)。
pub fn place(
    bar: (i32, i32, i32, i32),
    work: (i32, i32, i32, i32),
    vertical: bool,
    size: (i32, i32),
    gap: i32,
) -> (i32, i32, &'static str) {
    let (bx, by, bw, bh) = bar;
    let (mx, my, mw, mh) = work;
    let (pw, ph) = size;
    let clamp = |v: i32, lo: i32, hi: i32| if hi < lo { lo } else { v.max(lo).min(hi) };

    if vertical {
        // 侧边栏:横条贴左 → 浮窗在右;贴右 → 浮窗在左
        let on_left = bx + bw / 2 < mx + mw / 2;
        let x = if on_left {
            bx + bw + gap
        } else {
            bx - gap - pw
        };
        return (
            clamp(x, mx, mx + mw - pw),
            clamp(by, my, my + mh - ph),
            if on_left { "right" } else { "left" },
        );
    }

    // 横排:优先下方,下方放不下且上方更宽裕时放到上方
    let below = my + mh - (by + bh);
    let above = by - my;
    let below_ok = below >= gap + ph;
    let side = if below_ok || below >= above {
        "below"
    } else {
        "above"
    };
    let y = if side == "below" {
        by + bh + gap
    } else {
        by - gap - ph
    };
    // 横排时窗口 x 与横条对齐,卡片可见左缘也自然对齐(双方透明余量相同)。
    (
        clamp(bx, mx, mx + mw - pw),
        clamp(y, my, my + mh - ph),
        side,
    )
}

/// 当前横条矩形与是否竖排(物理像素)。
type Rect = (i32, i32, i32, i32);
fn bar_geometry(app: &AppHandle) -> Option<(Rect, Rect, bool)> {
    super::island_window::bar_geometry(app)
}

/// 用户点击图标后常驻的类别:自动收起(鼠标离开)对它无效。
static PINNED: Mutex<Option<&'static str>> = Mutex::new(None);

/// 应用尺寸与位置;高度随内容走,只在真正变化时才动窗口。
fn layout(app: &AppHandle, kind: &str, content_h: f64) -> Result<(), String> {
    let w = ensure_window(app)?;
    let Some((bar, work, vertical)) = bar_geometry(app) else {
        return Err("状态岛尚未显示".to_string());
    };
    let scale = w.scale_factor().map_err(|e| e.to_string())?;
    let pad = super::island_window::FRAME_PAD;
    // 横排直接复用横条原生宽度;竖排只有 44px,改用记住的横排宽度。
    let pw = if vertical {
        ((super::island_window::current_width() + pad * 2.0) * scale).round() as i32
    } else {
        bar.2
    };
    // 高度由前端量出来的内容高度决定,并限制在横条以外的可用空间内。
    // 下限只留「标题 + 一行」的余量,避免少内容时也被撑出一大块空白。
    let room = ((work.3 - bar.3) as f64 / scale - GAP - 20.0).max(120.0);
    let ph = ((content_h.clamp(56.0, room) + pad * 2.0) * scale).round() as i32;
    // place 使用原生窗口矩形;扣掉双方透明余量后,可见卡片间距仍等于 GAP。
    let gap = ((GAP - pad * 2.0) * scale).round() as i32;
    let (px, py, _side) = place(bar, work, vertical, (pw, ph), gap);
    // 同位置同尺寸且已可见时不再做窗口操作:set_size/set_position 会触发一次
    // 原生重排与重绘,悬停来回切换时最容易看出闪动。
    let target = (px, py, pw.max(1) as u32, ph.max(1) as u32);
    let same = LAST.lock().ok().and_then(|l| *l) == Some(target) && w.is_visible().unwrap_or(false);
    if !same {
        super::snap_guard::allow_resize_for(600);
        w.set_size(PhysicalSize::new(target.2, target.3))
            .map_err(|e| format!("调整浮窗尺寸失败: {e}"))?;
        let _ = w.set_position(PhysicalPosition::new(px, py));
        if let Ok(mut last) = LAST.lock() {
            *last = Some(target);
        }
    }
    if !w.is_visible().unwrap_or(false) {
        w.show().map_err(|e| format!("显示浮窗失败: {e}"))?;
    }
    if let Ok(mut cur) = CURRENT.lock() {
        *cur = Some(match kind {
            "stash" => "stash",
            "pins" => "pins",
            _ => "tasks",
        });
    }
    Ok(())
}

/// 显示指定类别的浮窗(自动换内容、换高度、换位置)。
pub fn show(app: &AppHandle, kind: &str) -> Result<(), String> {
    let i = idx(kind).ok_or_else(|| "未知的状态岛浮窗".to_string())?;
    let ch = HEIGHTS.lock().map(|h| h[i]).unwrap_or(0.0);
    // 首次打开还不知道内容多高:先用小高度露头,等前端量完再长到真实高度,
    // 避免「先撑到 380 再缩回去」的跳动。
    layout(app, kind, if ch > 0.0 { ch } else { 120.0 })?;
    // 内容切换由事件驱动:浮窗可能已经被复用,不能靠首次挂载决定渲染什么
    let _ = app.emit_to(
        POPUP_LABEL,
        "island://popup",
        serde_json::json!({ "kind": kind }),
    );
    Ok(())
}

/// 内容渲染后回报真实高度:窗口跟着内容收缩/伸展,不留多余高度。
pub fn fit(app: &AppHandle, content_h: f64) -> Result<(), String> {
    let Some(kind) = CURRENT.lock().ok().and_then(|c| *c) else {
        return Ok(());
    };
    if let (Some(i), Ok(mut h)) = (idx(kind), HEIGHTS.lock()) {
        h[i] = content_h;
    }
    layout(app, kind, content_h)
}

/// 立即收起(忽略常驻标记):关岛、拖横条时使用。
pub fn force_hide(app: &AppHandle) {
    if let Ok(mut cur) = CURRENT.lock() {
        *cur = None;
    }
    if let Ok(mut pin) = PINNED.lock() {
        *pin = None;
    }
    // 先让前端播完抽屉收起(210ms),再多留一点余量后真正隐藏窗口
    let _ = app.emit_to(POPUP_LABEL, "island://popup-close", ());
    let app2 = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(250));
        let closed = CURRENT.lock().map(|c| c.is_none()).unwrap_or(false);
        if closed && let Some(w) = app2.get_webview_window(POPUP_LABEL) {
            let _ = w.hide();
        }
    });
}

/// 自动收起:鼠标离开时调用;常驻状态下不收起。
pub fn hide(app: &AppHandle) {
    if super::island_drag::drag_active() {
        return;
    }
    let cur = CURRENT.lock().ok().and_then(|c| *c);
    let pinned = PINNED.lock().ok().and_then(|p| *p);
    if let (Some(cur), Some(pin)) = (cur, pinned)
        && cur == pin
    {
        return;
    }
    force_hide(app);
}

/// 通知横条与浮窗「鼠标还在岛内」,用于取消各自的延时收起。
pub fn hold(app: &AppHandle) {
    let _ = app.emit("island://hold", ());
}

#[tauri::command]
pub fn island_popup_show(app: AppHandle, kind: String) -> Result<(), String> {
    show(&app, &kind)
}

#[tauri::command]
pub fn island_popup_hide(app: AppHandle) {
    hide(&app);
}

/// 前端量完内容高度后回报,窗口按真实高度收缩。
#[tauri::command]
pub fn island_popup_fit(app: AppHandle, height: f64) -> Result<(), String> {
    fit(&app, height)
}

/// 点击同一个按钮 = 收起,点另一个 = 切换内容;点击即常驻,鼠标离开也不收。
/// 点击图标:悬停弹出的只是「预览」,点击后转为常驻;已常驻时再点同一个才收起。
///
/// 鼠标必须先经过图标才能点击,悬停预览一定先于点击发生,
/// 所以这里不能用「正在显示就收起」判断,否则点击会把刚刚弹出的窗口立刻关掉。
#[tauri::command]
pub fn island_popup_toggle(app: AppHandle, kind: String) -> Result<(), String> {
    let cur = CURRENT.lock().ok().and_then(|c| *c);
    let pin = PINNED.lock().ok().and_then(|p| *p);
    if cur == Some(kind.as_str()) && pin == Some(kind.as_str()) {
        force_hide(&app);
        return Ok(());
    }
    let key = match kind.as_str() {
        "stash" => "stash",
        "pins" => "pins",
        _ => "tasks",
    };
    if let Ok(mut p) = PINNED.lock() {
        *p = Some(key);
    }
    show(&app, &kind)
}

#[tauri::command]
pub fn island_popup_hold(app: AppHandle) {
    hold(&app);
}

#[cfg(test)]
#[path = "island_popup/tests.rs"]
mod tests;
