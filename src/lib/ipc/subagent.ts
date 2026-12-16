//! 子代理注册表 IPC(P1):设置页可视化读取内置角色清单。
//!
//! 对应 Rust 侧 `subagent::registry::list_specs` / `list_subagent_specs` 命令。

import { invoke } from '@tauri-apps/api/core';

/** 子代理注册表条目(对齐 Rust `SubagentSpecDto`)。 */
export interface SubagentSpecDto {
  id: string;
  display_name: string;
  /** 一句话场景描述:主代理路由信号(P2 router 直接读它)。 */
  description: string;
  /** 内置角色不可在设置页删除。 */
  builtin: boolean;
  /** 该角色允许的工具数(只展示规模,不暴露具体清单)。 */
  tool_count: number;
}

/** 列出全部内置子代理角色(供设置页「子代理注册表」可视化)。 */
export const listSubagentSpecs = () => invoke<SubagentSpecDto[]>('list_subagent_specs');
