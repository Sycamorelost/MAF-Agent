//! 中转站拖出:用 shell 的 `SHDoDragDrop` 把副本作为真实文件交给系统。
//!
//! 旧实现是「指针离开网格就复制到桌面」,落点被写死;这里改成标准拖放,
//! 目标可以是资源管理器、桌面或任意接受文件的应用。只要系统报告放置成功
//! (复制或移动),副本就算「已使用」:立刻删掉站内记录,并彻底删除缓存副本
//! (直接 `remove_file`,不经回收站,不留残留)。
//!
//! 两个实现取舍:
//! - 放独立线程:`SHDoDragDrop` 内部是模态消息循环,会阻塞到松手为止,
//!   在主线程(WebView 事件循环)里调会冻结整个界面;
//!
//! 拖放用 `SHDoDragDrop` 发起(不用 `DoDragDrop`),数据对象由 `SHCreateDataObject` 生成;
//! 投放成功与否靠自实现的 `IDropSource` 判断——shell 数据对象在资源管理器上是异步
//! 传输,系统最终返回值可能是 NONE,只能看拖动过程中目标给出过的效果位。

use tauri::{AppHandle, Manager};

use super::island_store;

/// 是否正在系统拖放中:期间禁止收起浮窗,否则拖到一半卡片会消失。
static DRAGGING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn dragging(active: bool) {
    DRAGGING.store(active, std::sync::atomic::Ordering::Release);
}

/// 供 `island_popup::hide` 判断:拖放期间先别收起。
pub fn drag_active() -> bool {
    DRAGGING.load(std::sync::atomic::Ordering::Acquire)
}

/// 可滚动目标给出的反馈位:只表示可以滚动,不代表文件已被接受。
const DROPEFFECT_SCROLL: u32 = 0x8000_0000;

/// 去掉滚动反馈位,只保留复制 / 移动 / 链接等真实交付效果。
pub fn effective_effect(effect: u32) -> u32 {
    effect & !DROPEFFECT_SCROLL
}

/// 拖放结果位 → 动作:0 = 未放置,1 = 复制,2 = 移动。
///
/// 两个位同时出现时按「移动」处理(资源管理器同盘拖出常返回 3)。
pub fn finish_reason(effect: u32) -> Option<&'static str> {
    if effect & 0x2 != 0 {
        Some("move")
    } else if effect & 0x1 != 0 {
        Some("copy")
    } else {
        None
    }
}

/// 一次拖放的结果。
pub struct Outcome {
    /// `SHDoDragDrop` 的返回值(shell 异步传输时可能是 NONE)。
    pub effect: u32,
    /// 拖动过程中目标端给出过的有效效果位;非 0 说明指针进过愿意接收的目标。
    pub target_effect: u32,
    /// 是否以「松手放置」结束(false = Esc 取消)。
    pub dropped: bool,
    /// 是否按过 Esc。
    pub escaped: bool,
}

/// 是否算「已经交付到用户选定的位置」:松手放下(不是 Esc 取消),且系统返回了效果位
/// 或目标明确表示过愿意接收。
pub fn delivered(outcome: &Outcome) -> bool {
    outcome.dropped
        && !outcome.escaped
        && (effective_effect(outcome.target_effect) != 0 || finish_reason(outcome.effect).is_some())
}

#[cfg(windows)]
#[path = "island_drag/win.rs"]
mod platform;

#[cfg(not(windows))]
mod platform {
    use std::path::Path;

    use super::Outcome;

    pub fn drag(_hwnd: isize, _path: &Path) -> Result<Outcome, String> {
        Err("当前平台暂不支持把文件拖出中转站".to_string())
    }

    pub fn cursor_in(_rect: Option<(i32, i32, i32, i32)>) -> bool {
        false
    }
}

/// 浮窗窗口矩形(物理像素),拖放结束后判断光标是否还在卡片里。
fn popup_rect(app: &AppHandle) -> Option<(i32, i32, i32, i32)> {
    let w = app.get_webview_window(super::island_popup::POPUP_LABEL)?;
    let p = w.outer_position().ok()?;
    let s = w.outer_size().ok()?;
    Some((p.x, p.y, s.width as i32, s.height as i32))
}

/// 交付成功后尽快清理缓存文件。
///
/// 资源管理器对 shell 数据对象是异步传输:松手后先留几秒给目标端读完源文件,
/// 然后直接 `remove_file`(不进回收站)。文件仍被占用时会短暂重试;
/// 万一本轮删不掉,下次启动的 `purge_orphans` 会继续兜底。
fn cleanup_later(path: String) {
    std::thread::spawn(move || {
        for attempt in 0..30 {
            let wait = if attempt == 0 { 3 } else { 2 };
            std::thread::sleep(std::time::Duration::from_secs(wait));
            if in_stash(&path) {
                return;
            }
            match std::fs::remove_file(&path) {
                Ok(()) => return,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
                Err(_) => continue,
            }
        }
    });
}

/// 该路径是否仍被中转站记录引用(防止误删刚重新加入的同一文件)。
fn in_stash(path: &str) -> bool {
    island_store::lock()
        .ok()
        .and_then(|c| {
            c.query_row(
                "SELECT COUNT(*) FROM island_stash WHERE path = ?1",
                [path],
                |r| r.get::<_, i64>(0),
            )
            .ok()
        })
        .unwrap_or(0)
        > 0
}

/// 光标是否落在本应用自己的窗口上(主窗、横条、浮窗)。
///
/// WebView2 本身就是投放目标:拖到主窗上也会返回 COPY,但文件其实没交付到任何
/// 用户位置。这种情况必须排除,否则会误删中转记录。
#[cfg(windows)]
fn cursor_over_self() -> bool {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, WindowFromPoint};
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            return false;
        }
        let under = WindowFromPoint(pt);
        let mut pid = 0u32;
        windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(under, Some(&mut pid));
        pid == windows::Win32::System::Threading::GetCurrentProcessId()
    }
}

#[cfg(not(windows))]
fn cursor_over_self() -> bool {
    false
}

/// 拖出副本:在拥有浮窗句柄的主线程里发起系统拖放,松手后再处理结果。
///
/// 不能放后台线程(见 `platform::drag` 的注释):OLE 模态循环必须和窗口同线程,
/// 否则鼠标消息进不了循环,拖放会瞬间结束、文件落在原地不动。
pub fn drag_out(app: &AppHandle, id: i64, copy: String) {
    let app_main = app.clone();
    let hwnd = app
        .get_webview_window(super::island_popup::POPUP_LABEL)
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as isize)
        .unwrap_or(0);
    dragging(true);
    let queued = app.run_on_main_thread(move || {
        let outcome = match platform::drag(hwnd, std::path::Path::new(&copy)) {
            Ok(o) => o,
            Err(e) => {
                log::warn!("[island] {e}");
                Outcome {
                    effect: 0,
                    target_effect: 0,
                    dropped: false,
                    escaped: false,
                }
            }
        };
        dragging(false);
        // 交付成功(复制或移动,且不是 Esc 取消、也不是落在本应用自己的窗口上)即为
        // 「已使用」:记录立即删除,缓存文件延后清理。资源管理器对 shell 数据对象是
        // **异步**传输:松手后它才去读源文件,立刻删缓存会让目标端拿到空文件(实测)。
        let over_self = cursor_over_self();
        if delivered(&outcome) && !over_self {
            if let Ok(conn) = island_store::lock() {
                let _ = conn.execute("DELETE FROM island_stash WHERE id = ?1", [id]);
            }
            super::island::emit_update(&app_main);
            cleanup_later(copy.clone());
        }
        // 拖放期间浮窗被临时禁止收起;松手后光标不在卡片里才收
        if !platform::cursor_in(popup_rect(&app_main)) {
            super::island_popup::force_hide(&app_main);
        }
    });
    if queued.is_err() {
        dragging(false);
    }
}

#[cfg(test)]
mod tests {
    use super::{Outcome, delivered, effective_effect, finish_reason};

    /// 只有复制 / 移动算成功放置;取消或链接不改变站内记录。
    #[test]
    fn finish_reason_maps_effects() {
        assert_eq!(finish_reason(0), None);
        assert_eq!(finish_reason(4), None);
        assert_eq!(finish_reason(1), Some("copy"));
        assert_eq!(finish_reason(2), Some("move"));
        assert_eq!(finish_reason(3), Some("move"));
    }

    /// 可滚动目标的 `DROPEFFECT_SCROLL` 高位不能被当成文件已交付。
    #[test]
    fn delivered_ignores_scroll_feedback() {
        assert_eq!(effective_effect(0x8000_0000), 0);
        assert_eq!(effective_effect(0x8000_0001), 1);

        let scroll_only = Outcome {
            effect: 0,
            target_effect: 0x8000_0000,
            dropped: true,
            escaped: false,
        };
        assert!(!delivered(&scroll_only));

        let copy = Outcome {
            effect: 1,
            target_effect: 0x8000_0001,
            dropped: true,
            escaped: false,
        };
        assert!(delivered(&copy));
    }
}
