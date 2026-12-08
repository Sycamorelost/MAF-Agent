//! N7:单实例。
//!
//! 第二个进程启动时把已有窗口唤到前台然后自行退出,避免两个实例同时写同一个
//! SQLite(以及重复拉起 MCP server)。插件必须是 Builder 上注册的第一个插件。

use tauri::{AppHandle, Manager, Runtime};

fn focus_any_window<R: Runtime>(app: &AppHandle<R>) {
    let window = app
        .get_webview_window("main")
        .or_else(|| app.webview_windows().into_values().next());
    let Some(window) = window else {
        log::warn!("单实例回调:没有可唤起的窗口");
        return;
    };
    // 托盘关闭后窗口可能是 hide 状态,先 show 再 unminimize,否则 set_focus 无效
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

pub fn init<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri_plugin_single_instance::init(|app, _argv, _cwd| {
        focus_any_window(app);
    })
}
