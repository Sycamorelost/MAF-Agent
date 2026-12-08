//! UI 质量闭环:Rust 侧设计审计、渲染采集与调试编排。
//!
//! - `design_audit`:静态设计令牌 / 四态扫描(CSS + 组件源码)
//! - `preview_probe`:隐藏 WebView 打开 dev server,采集 console、溢出、关键元素与 axe 结果
//! - `debug_run`:复现命令 + 证据 + 假设表模板
//!
//! 这些能力只读或只产生证据,不修改用户代码;真正的修复仍由模型按工具结果完成。

pub mod design_audit;
pub mod preview_probe;
mod probe_scripts;

use std::sync::OnceLock;

static APP: OnceLock<tauri::AppHandle> = OnceLock::new();

/// 启动时登记 AppHandle,供无 AppHandle 参数的内置工具(design_check / debug_run)创建隐藏预览窗口。
pub(crate) fn set_app_handle(handle: tauri::AppHandle) {
    let _ = APP.set(handle);
}

pub(crate) fn app_handle() -> Option<&'static tauri::AppHandle> {
    APP.get()
}
