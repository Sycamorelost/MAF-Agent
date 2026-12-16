//! 子代理注册表 Tauri commands(P0):设置页可视化读取角色清单。

use crate::subagent::registry::{list_specs, SubagentSpecDto};

/// 列出全部内置子代理角色(供设置页「子代理注册表」可视化)。
#[tauri::command]
pub async fn list_subagent_specs() -> Vec<SubagentSpecDto> {
    list_specs()
}
