//! MCP 工具元数据审计视图（W2.2）：只读展示快照与最近变更，不提供任何修改入口。

use crate::mcp::tool_watch::{self, ToolWatchView};
use crate::paths::data_dir;

/// 读取工具指纹快照、可疑模式命中与最近一次变更记录。
#[tauri::command]
pub async fn mcp_tool_watch() -> Result<ToolWatchView, String> {
    Ok(tool_watch::view(&data_dir()))
}
