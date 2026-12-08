//! 桌面状态岛(S5)IPC:横条聚合数据 / 文件中转 / 快捷操作 / 快捷方式。
//!
//! 后端命令见 `src-tauri/src/commands/island*.rs`,数据层见 `island_store.rs`。
import { invoke } from '@tauri-apps/api/core';

/** 横条展示的聚合数据(也是 `island://update` 事件的 payload)。 */
export interface IslandStats {
  running_tasks: number;
  pending_tasks: number;
  stash_count: number;
  pins_count: number;
  pending_decisions: number;
}

/** 文件中转条目。 */
export interface StashItem {
  id: number;
  name: string;
  kind: string;
  /** 托管副本路径(位于数据目录 island_stash/ 下,站内操作只动这份)。 */
  path: string;
  /** 源文件路径(拖入时的原始位置;空串 = 旧记录)。 */
  source_path: string;
  size: number;
  created_at: string;
  expires_at: string | null;
}

/** 快捷方式条目。 */
export interface PinItem {
  id: number;
  label: string;
  target: string;
  kind: string;
  sort_order: number;
}

/** 待决策事项(岛上可直接点选选项)。 */
export interface ActionDecision {
  decision_id: string;
  session_id: string;
  session_title: string;
  topic: string;
  questions: {
    id: string;
    prompt: string;
    context?: string | null;
    required: boolean;
    selection_mode: string;
    allow_custom: boolean;
    options: { id: string; title: string; description?: string | null }[];
  }[];
}

/** 待审批事项(MCP 工具调用)。 */
export interface ActionApproval {
  approval_id: string;
  server_name: string;
  tool_name: string;
  risk: 'low' | 'medium' | 'high';
  reason: string;
}

/** 进行中 / 待处理任务。 */
export interface ActionTask {
  id: string;
  session_id: string;
  title: string;
  status: string;
}

/** 浮层方位:横排时在上/下,竖排(侧边栏)时在左/右。 */
export interface IslandDock {
  side: '' | 'below' | 'above' | 'left' | 'right';
  vertical: boolean;
}

/** 快捷操作聚合。 */
export interface IslandActions {
  decisions: ActionDecision[];
  approvals: ActionApproval[];
  tasks: ActionTask[];
}

/** 切换状态岛显隐,返回切换后是否可见。 */
export const toggleIsland = (): Promise<boolean> => invoke('toggle_island');

/** 状态岛当前是否已展示(补事件早于监听的竞态)。 */
export const islandState = (): Promise<boolean> => invoke('island_state');

/** 拉取横条聚合数据(首次挂载 / 轮询兜底)。 */
export const islandStats = (): Promise<IslandStats> => invoke('island_stats');

/** 文件中转列表。 */
export const islandStashList = (): Promise<StashItem[]> => invoke('island_stash_list');

/** 移除中转记录(删除托管副本,不动源文件)。 */
export const islandStashRemove = (id: number): Promise<void> => invoke('island_stash_remove', { id });

/** 用系统默认程序打开中转副本。 */
export const islandStashOpen = (id: number): Promise<void> => invoke('island_stash_open', { id });

/** 在资源管理器中定位中转副本。 */
export const islandStashReveal = (id: number): Promise<void> => invoke('island_stash_reveal', { id });

/** 在资源管理器中定位原始文件。 */
export const islandStashRevealSource = (id: number): Promise<void> =>
  invoke('island_stash_reveal_source', { id });

/**
 * 中转副本另存为 / 转移出站(弹出保存对话框)。
 * `moveOut=true` 表示写成功后从站内移除。
 */
export const islandStashExport = (id: number, moveOut: boolean): Promise<string | null> =>
  invoke('island_stash_export', { id, moveOut });

/** 拖出窗口:直接移到桌面并从站内移除(不弹任何确认框),返回落地路径。 */
export const islandStashEject = (id: number): Promise<string> => invoke('island_stash_eject', { id });

/** 拖出到任意目标:发起系统级拖放,落点由用户决定。 */
export const islandStashDrag = (id: number): Promise<void> => invoke('island_stash_drag', { id });

/** 打开中转站专用文件夹。 */
export const islandOpenStashDir = (): Promise<void> => invoke('island_open_stash_dir');

/** 查询横条方位(横排 / 竖排),挂载时同步用。 */
export const islandDock = (): Promise<IslandDock> => invoke('island_dock');

/** 显示 / 切换状态岛浮窗(kind: stash | pins | tasks)。 */
export const islandPopupShow = (kind: string): Promise<void> => invoke('island_popup_show', { kind });

export const islandPopupHide = (): Promise<void> => invoke('island_popup_hide');

export const islandPopupToggle = (kind: string): Promise<void> => invoke('island_popup_toggle', { kind });

/** 浮窗内容高度变化后回报,窗口按真实高度收缩。 */
export const islandPopupFit = (height: number): Promise<void> => invoke('island_popup_fit', { height });

/** 通知横条与浮窗「鼠标还在岛内」,取消各自的延时收起。 */
export const islandPopupHold = (): Promise<void> => invoke('island_popup_hold');

/** 拖动结束:记录横条位置与停靠形态(贴左/右屏边自动竖排)。 */
export const islandCapture = (): Promise<IslandDock> => invoke('island_capture');

/** 打开系统文件选择器,选中的文件复制进中转站;返回新增条数。 */
export const islandPickFiles = (): Promise<number> => invoke('island_pick_files');

/** 拖入文件路径批量复制进中转站;返回新增条数。 */
export const islandDropPaths = (paths: string[]): Promise<number> => invoke('island_drop_paths', { paths });

/** 清空中转站(删除全部托管副本,不动源文件)。 */
export const islandStashClear = (): Promise<void> => invoke('island_stash_clear');

/** 快捷操作清单(待决策 / 待审批 / 进行中任务)。 */
export const islandActions = (): Promise<IslandActions> => invoke('island_actions');

/** 从状态岛跳回指定会话(显示主窗并导航)。 */
export const islandOpenSession = (sessionId: string): Promise<void> =>
  invoke('island_open_session', { sessionId });

/** 快捷方式列表。 */
export const islandPinsList = (): Promise<PinItem[]> => invoke('island_pins_list');

/** 追加快捷方式。 */
export const islandPinsAdd = (label: string, target: string, kind: string): Promise<number> =>
  invoke('island_pins_add', { label, target, kind });

/** 删除快捷方式。 */
export const islandPinsRemove = (id: number): Promise<void> => invoke('island_pins_remove', { id });

/** 调整快捷方式排序。 */
export const islandPinsReorder = (id: number, sort_order: number): Promise<void> =>
  invoke('island_pins_reorder', { id, sort_order });

/** 打开一条快捷方式(会话 / 路径 / 网址)。 */
export const islandPinOpen = (id: number): Promise<void> => invoke('island_pin_open', { id });

/** 打开主窗并跳到设置页(快捷方式在设置里维护)。 */
export const islandOpenSettings = (): Promise<void> => invoke('island_open_settings');
