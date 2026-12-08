//! 窗口 / 小窗 / 托盘菜单的原生调用 —— 组件不得直接 invoke。
//!
//! 这些命令只操作窗口壳层(标题栏、小窗透明度、托盘菜单贴合),
//! 与内容域 IPC 分开,但仍集中在 `src/lib/ipc/` 这一唯一入口。

import { invoke } from '@tauri-apps/api/core';

// ============ 主窗口标题栏 ============

export const toggleMainMaximize = () => invoke<void>('toggle_main_maximize');

// ============ 小窗(popout) ============

/** 小窗当前是否已经打开过(主窗口隐藏时也能恢复)。 */
export const popoutOpenState = () => invoke<boolean>('popout_open_state');

/** 切换小窗显示状态,返回切换后是否可见。 */
export const togglePopout = () => invoke<boolean>('toggle_popout');

/** 小窗整窗透明度(百分比 10–100)。 */
export const setPopoutAlpha = (alphaPct: number) =>
  invoke<void>('set_popout_alpha', { alphaPct });

// ============ 文件阅读器 ============

export interface DocText {
  text: string;
  bytes: number;
}

/** 文件阅读器整份读取:不设字符上限(与 Agent 用的 fs_read_text 截断策略区分)。 */
export const docReadText = (path: string, sessionId?: string | null) =>
  invoke<DocText>('doc_read_text', { path, sessionId: sessionId ?? null });

export interface DocFilePick {
  path: string;
  name: string;
}

/** 原生「打开文件」对话框,只允许 md / txt;取消返回 null。 */
export const pickDocFile = () => invoke<DocFilePick | null>('pick_doc_file');

// ============ 托盘菜单 ============

export type TrayMenuAction = 'show' | 'popout' | 'island' | 'close' | 'quit';

/** 托盘菜单按钮动作(后端执行后收起菜单)。 */
export const trayMenuAction = (action: TrayMenuAction) =>
  invoke<void>('tray_menu_action', { action });

export interface TrayMenuFit {
  width: number;
  height: number;
  cardWidth: number;
  cardHeight: number;
  offsetX: number;
  offsetY: number;
}

/** 菜单窗口按卡片实际尺寸收缩,并重新贴合托盘图标。 */
export const trayMenuFit = (fit: TrayMenuFit) => invoke<void>('tray_menu_fit', { ...fit });
