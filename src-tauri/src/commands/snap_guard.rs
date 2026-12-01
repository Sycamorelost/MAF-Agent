//! 关闭 Windows「Aero Snap」(把窗口拖到屏幕边缘自动放大 / 贴边分屏)。
//!
//! Snap 的落地动作是系统向窗口发一次「移动 + 缩放」的 SetWindowPos:
//! 拖到左/右/上/下边缘时,系统会把窗口改成半屏或整屏尺寸。这里给主窗与小窗
//! 挂一个窗口过程钩子,在 `WM_WINDOWPOSCHANGING` 里把「非本应用主动触发」的
//! 尺寸变化拦掉——窗口既不会被放大,也不会被挪位。
//!
//! 放行条件(满足其一):
//! - 当前不在「标题栏拖动」状态(手动拖边缩放走 `WM_NCLBUTTONDOWN` 的 HTLEFT/HTRIGHT…,
//!   不是 HTCAPTION,因此一律放行——否则拖边放大也会被拦);
//! - 应用内「最大化 / 还原」按钮:先调用 [`toggle_main_maximize`],开一个短暂的放行窗口;
//! - 窗口当前处于最大化状态(拖出最大化窗口时会先还原);
//! - 目标尺寸比当前小(还原 / 缩小);
//! - 上一条消息是 `WM_DPICHANGED`(跨屏 DPI 变化,系统会顺带调整尺寸)。
//!
//! 以上都不满足且尺寸要变 → 判定为 Snap,丢弃这次移动与缩放。

use tauri::AppHandle;

#[cfg(windows)]
mod imp {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        DefWindowProcW, GWLP_WNDPROC, GetWindowRect, IsZoomed, SWP_NOMOVE, SWP_NOSIZE,
        SetWindowLongPtrW, WINDOWPOS, WM_CANCELMODE, WM_DPICHANGED, WM_EXITSIZEMOVE,
        WM_NCLBUTTONDOWN, WM_WINDOWPOSCHANGING,
    };

    /// hwnd -> 原始窗口过程,用于链式调用回 tao 的处理
    static ORIG_PROCS: Mutex<Option<HashMap<isize, isize>>> = Mutex::new(None);
    /// 主动缩放放行截止时间(UNIX 毫秒);0 = 没有放行
    static ALLOW_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
    /// 上一条消息是 WM_DPICHANGED,下一条尺寸变化放行
    static DPI_PENDING: AtomicBool = AtomicBool::new(false);
    /// 正在被「标题栏拖动」的窗口 hwnd(0 = 没有);拖边缩放不会写这个值
    static MOVING: AtomicIsize = AtomicIsize::new(0);
    /// HTCAPTION(标题栏拖动命中码)
    const HT_CAPTION: i32 = 2;

    fn now_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    /// 开一个 ms 毫秒的「允许缩放」窗口(供最大化 / 还原按钮使用)。
    pub fn allow_resize_for(ms: u64) {
        ALLOW_UNTIL_MS.store(now_ms() + ms, Ordering::Release);
    }

    unsafe extern "system" fn guard_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_DPICHANGED {
            DPI_PENDING.store(true, Ordering::Release);
        } else if msg == WM_NCLBUTTONDOWN && wparam.0 as i32 == HT_CAPTION {
            // 只在「抓标题栏拖动」时进入拦截态;拖边是 HTLEFT/HTRIGHT/…,不进这里
            MOVING.store(hwnd.0 as isize, Ordering::Release);
        } else if msg == WM_EXITSIZEMOVE || msg == WM_CANCELMODE {
            if MOVING.load(Ordering::Acquire) == hwnd.0 as isize {
                MOVING.store(0, Ordering::Release);
            }
        } else if msg == WM_WINDOWPOSCHANGING && lparam.0 != 0 {
            unsafe {
                let wp = &mut *(lparam.0 as *mut WINDOWPOS);
                let mut rect = RECT::default();
                if GetWindowRect(hwnd, &mut rect).is_ok() {
                    let (cur_w, cur_h) = (rect.right - rect.left, rect.bottom - rect.top);
                    let resized = wp.cx != cur_w || wp.cy != cur_h;
                    // 初始尚未布局(0 尺寸)时不拦
                    if resized && cur_w > 0 && cur_h > 0 {
                        let moving = MOVING.load(Ordering::Acquire) == hwnd.0 as isize;
                        let dpi = DPI_PENDING.swap(false, Ordering::AcqRel);
                        let allowed = !moving
                            || dpi
                            || now_ms() < ALLOW_UNTIL_MS.load(Ordering::Acquire)
                            || IsZoomed(hwnd).as_bool()
                            || (wp.cx as i64 * wp.cy as i64) < (cur_w as i64 * cur_h as i64);
                        if !allowed {
                            wp.flags |= SWP_NOSIZE | SWP_NOMOVE;
                        }
                    }
                }
            }
        }

        let prev = ORIG_PROCS.lock().ok().and_then(|slot| {
            slot.as_ref()
                .and_then(|m| m.get(&(hwnd.0 as isize)).copied())
        });
        unsafe {
            match prev {
                Some(p) if p != 0 => {
                    let f: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT =
                        std::mem::transmute(p);
                    f(hwnd, msg, wparam, lparam)
                }
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
    }

    /// 给窗口安装 Snap 拦截钩子(同一窗口只装一次)。
    pub fn install(win: &tauri::WebviewWindow) {
        let Ok(hwnd) = win.hwnd() else {
            return;
        };
        let key = hwnd.0 as isize;
        {
            let Ok(mut slot) = ORIG_PROCS.lock() else {
                return;
            };
            let map = slot.get_or_insert_with(HashMap::new);
            if map.contains_key(&key) {
                return;
            }
        }
        // 先落到函数指针再转整数:函数 item 直接 as usize 会触发
        // 「direct cast of function item into an integer」警告(edition 2024 lint)。
        let proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT = guard_proc;
        let prev = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, proc as usize as isize) };
        if prev != 0
            && let Ok(mut slot) = ORIG_PROCS.lock()
        {
            slot.get_or_insert_with(HashMap::new).insert(key, prev);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn allow_resize_for(_ms: u64) {}
    pub fn install(_win: &tauri::WebviewWindow) {}
}

pub use imp::{allow_resize_for, install};

/// 应用内「最大化 / 还原」按钮:先开 400ms 放行窗口,再交给系统执行。
///
/// 放行窗口是必要的,否则窗口过程会把最大化当 Snap 拦掉;400ms 足够覆盖
/// Tauri 把调用派发到事件循环线程的延迟,又短到不可能和用户拖拽重叠。
#[cfg(windows)]
#[tauri::command]
pub fn toggle_main_maximize(app: AppHandle) -> Result<(), String> {
    use tauri::Manager;
    let w = app
        .get_webview_window("main")
        .ok_or_else(|| "主窗口不存在".to_string())?;
    allow_resize_for(400);
    let maximized = w.is_maximized().unwrap_or(false);
    let r = if maximized {
        w.unmaximize()
    } else {
        w.maximize()
    };
    r.map_err(|e| e.to_string())
}

#[cfg(not(windows))]
#[tauri::command]
pub fn toggle_main_maximize(_app: AppHandle) -> Result<(), String> {
    Ok(())
}
