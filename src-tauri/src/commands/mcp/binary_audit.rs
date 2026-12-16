//! W2.3 本地 MCP 二进制登记命令：查看、显式检测、锁定 npx 版本。
//!
//! 只读本机文件与本地 npm 缓存，不下载、不安装、不改变默认放行与审批策略。

use tauri::State;

use crate::mcp::binary_registry::{self, BinaryRegistryView};
use crate::paths::data_dir;

use super::McpState;

/// 读取已落盘的登记（不执行任何命令）。
#[tauri::command]
pub async fn mcp_binary_registry() -> Result<BinaryRegistryView, String> {
    Ok(binary_registry::view(&data_dir()))
}

/// 重新检测所有 stdio server 的命令路径、版本与哈希。
#[tauri::command]
pub async fn mcp_scan_binaries(state: State<'_, McpState>) -> Result<BinaryRegistryView, String> {
    let servers = state
        .0
        .lock()
        .map_err(|e| format!("lock 失败: {e}"))?
        .servers
        .clone();
    Ok(binary_registry::scan(&data_dir(), &servers).await)
}

/// 用本地 npm 缓存中的已安装版本锁定当前 npx 包（不联网查询）。
#[tauri::command]
pub async fn mcp_pin_npx(
    server: String,
    state: State<'_, McpState>,
) -> Result<BinaryRegistryView, String> {
    let mut cfg = state
        .0
        .lock()
        .map_err(|e| format!("lock 失败: {e}"))?
        .clone();
    let target = cfg
        .servers
        .iter_mut()
        .find(|s| s.name == server)
        .ok_or_else(|| format!("server `{server}` 不存在"))?;
    let roots = binary_registry::npx_cache_roots();
    target.args = binary_registry::pin_args(&target.args, &roots)?;
    let dir = data_dir();
    crate::mcp::save(&dir, &cfg)?;
    *state.0.lock().unwrap() = cfg;
    Ok(binary_registry::view(&dir))
}
