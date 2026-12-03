//! 工作区状态:分割树 + 标签顺序 + 激活面板。
//!
//! 持久化到 localStorage(workspace-state, v2);旧版 6 宫格状态自动迁移。
//! 面板内容组件仍是原 ChatPage / DocPane,不复制任何会话逻辑。

import { create } from 'zustand';

import type { LayoutId } from '../lib/workspace/layouts';
import { layoutForSession, rememberLayout } from '../lib/workspace/sessionMemory';
import {
  makeDocPane,
  makeInspectorPane,
  makeSessionPane,
  type DocRef,
  type WorkspacePane,
} from '../lib/workspace/panes';
import {
  WORKSPACE_KEY_V2,
  findInspectorPane,
  leavesOf,
  makePaneNode,
  movePaneToEdge as movePaneInTree,
  moveId,
  paneIdsOf,
  parseWorkspaceV2,
  presetTree,
  removePaneNode,
  serializeWorkspaceV2,
  setSplitSizes,
  snapPaneToEdge,
  splitWithPane,
  updatePanePayload,
  type SplitEdge,
  type WorkspaceSnapshotV2,
} from '../lib/workspace/tree';

let seq = 0;
function newId(): string {
  seq += 1;
  return `pane-${Date.now().toString(36)}-${seq}`;
}

function readInitial(): WorkspaceSnapshotV2 {
  try {
    return parseWorkspaceV2(localStorage.getItem(WORKSPACE_KEY_V2), newId);
  } catch {
    return parseWorkspaceV2(null, newId);
  }
}

function persist(snap: WorkspaceSnapshotV2) {
  try {
    localStorage.setItem(WORKSPACE_KEY_V2, serializeWorkspaceV2(snap));
  } catch {
    /* 隐私模式等场景忽略 */
  }
}

export interface WorkspaceState extends WorkspaceSnapshotV2 {
  /** 重置为某个预设布局(多余的标签会被关闭) */
  setPreset: (layout: LayoutId) => void;
  activate: (paneId: string) => void;
  /** 给某个面板绑定/切换会话 */
  bindSession: (paneId: string, sessionId: string | null) => void;
  /** 打开文件阅读器;返回所在面板 id */
  openDoc: (doc: DocRef) => string;
  /** 关闭面板(树随之折叠;关闭最后一个则回到空会话面板) */
  closePane: (paneId: string) => void;
  /** 首次挂载时给第一个空会话面板接入最近会话 */
  autoBindFirst: (sessionId: string) => void;
  /** 标签拖拽排序 */
  reorderTab: (fromId: string, toId: string) => void;
  /** 从侧栏拖入/新建会话:在目标面板指定一侧分屏 */
  splitWithSession: (targetPaneId: string, edge: SplitEdge, sessionId: string | null) => void;
  /** 在会话面板右侧打开检查器分屏;已存在则激活。返回检查器面板 id */
  openInspector: (paneId: string) => string | null;
  /** 切换会话面板的检查器分屏(存在则关闭) */
  toggleInspector: (paneId: string) => void;
  /** 单会话页进入工作区:确保该会话有检查器分屏,返回是否成功 */
  openInspectorForSession: (sessionId: string) => boolean;
  /** 检查器面板切换绑定会话 */
  bindInspectorSession: (paneId: string, sessionId: string) => void;
  /** 标签 / 标题栏拖拽:把源面板移动到目标面板的指定一侧 */
  movePaneToEdge: (sourcePaneId: string, targetPaneId: string, edge: SplitEdge) => void;
  /** 面板标题栏吸附到边缘(当前面板留在该侧,另一侧留空) */
  snapToEdge: (paneId: string, edge: SplitEdge) => void;
  /** 拖动分割线 */
  resize: (splitId: string, sizes: number[]) => void;
  /** 整体恢复某份快照(标签顺序/激活面板会校正) */
  restore: (snap: WorkspaceSnapshotV2) => void;
  /** 从侧栏进入会话时尝试恢复该会话的分屏布局;恢复成功返回 true */
  restoreForSession: (sessionId: string) => boolean;
}

function apply(snap: WorkspaceSnapshotV2): WorkspaceSnapshotV2 {
  persist(snap);
  // 分屏状态按会话记忆:下次从侧栏进入该会话可原样恢复
  rememberLayout(snap);
  return snap;
}

/** 用新载荷替换某面板,保持其余状态不变。 */
function replacePane(
  snap: WorkspaceSnapshotV2,
  paneId: string,
  pane: WorkspacePane,
): WorkspaceSnapshotV2 {
  return apply({ ...snap, tree: updatePanePayload(snap.tree, paneId, pane) });
}

export const useWorkspaceStore = create<WorkspaceState>((set, get) => {
  const initial = readInitial();
  // 启动即回写一次按会话记忆:即便用户没在工作区操作就离开,
  // 「上次工作区里的会话」下次也能从侧栏原样恢复。
  rememberLayout(initial);
  return {
    ...initial,

    setPreset: (layout) => {
      const s = get();
      const current = leavesOf(s.tree).map((n) => n.pane);
      const tree = presetTree(layout, current, newId);
      const order = paneIdsOf(tree);
      set(apply({ tree, tabOrder: order, activeId: order[0] ?? null }));
    },

    activate: (paneId) => {
      const s = get();
      if (!s.tabOrder.includes(paneId)) return;
      set(apply({ ...s, activeId: paneId }));
    },

    bindSession: (paneId, sessionId) => {
      const s = get();
      const pane = makeSessionPane(paneId, sessionId);
      set({ ...replacePane(s, paneId, pane), activeId: paneId });
    },

    openDoc: (doc) => {
      const s = get();
      const leaves = leavesOf(s.tree);
      const same = leaves.find((n) => n.pane.kind === 'doc' && n.pane.doc?.path === doc.path);
      if (same) {
        set(apply({ ...s, activeId: same.id }));
        return same.id;
      }
      const empty = leaves.find((n) => n.pane.kind === 'session' && !n.pane.sessionId);
      if (empty) {
        const pane = makeDocPane(empty.id, doc);
        set(replacePane({ ...s, activeId: empty.id }, empty.id, pane));
        return empty.id;
      }
      const targetId = s.activeId && leaves.some((n) => n.id === s.activeId) ? s.activeId : leaves[0]?.id;
      if (!targetId) {
        const pane = makeDocPane(newId(), doc);
        const tree = makePaneNode(pane);
        set(apply({ tree, tabOrder: [pane.id], activeId: pane.id }));
        return pane.id;
      }
      const pane = makeDocPane(newId(), doc);
      const tree = splitWithPane(s.tree, targetId, 'right', pane, newId);
      set(apply({ tree, tabOrder: paneIdsOf(tree), activeId: pane.id }));
      return pane.id;
    },

    closePane: (paneId) => {
      const s = get();
      const idx = s.tabOrder.indexOf(paneId);
      const nextTree = removePaneNode(s.tree, paneId);
      if (!nextTree) {
        // 最后一个面板:保留窗口结构,退回未绑定会话
        const pane = makeSessionPane(newId());
        set(apply({ tree: makePaneNode(pane), tabOrder: [pane.id], activeId: pane.id }));
        return;
      }
      const order = s.tabOrder.filter((id) => id !== paneId);
      const ids = paneIdsOf(nextTree);
      for (const id of ids) if (!order.includes(id)) order.push(id);
      const active = order[Math.min(Math.max(idx - 1, 0), order.length - 1)] ?? null;
      set(apply({ tree: nextTree, tabOrder: order, activeId: active }));
    },

    autoBindFirst: (sessionId) => {
      const s = get();
      const target = leavesOf(s.tree).find((n) => n.pane.kind === 'session' && !n.pane.sessionId);
      if (!target) return;
      set(replacePane(s, target.id, makeSessionPane(target.id, sessionId)));
    },

    reorderTab: (fromId, toId) => {
      const s = get();
      const order = moveId(s.tabOrder, fromId, toId);
      if (order === s.tabOrder) return;
      set(apply({ ...s, tabOrder: order }));
    },

    splitWithSession: (targetPaneId, edge, sessionId) => {
      const s = get();
      if (!leavesOf(s.tree).some((n) => n.id === targetPaneId)) return;
      const pane = makeSessionPane(newId(), sessionId);
      const tree = splitWithPane(s.tree, targetPaneId, edge, pane, newId);
      set(apply({ tree, tabOrder: paneIdsOf(tree), activeId: pane.id }));
    },

    openInspector: (paneId) => {
      const s = get();
      const target = leavesOf(s.tree).find((n) => n.id === paneId);
      const sessionId = target?.pane.kind === 'session' ? target.pane.sessionId : null;
      if (!sessionId) return null;
      const existing = findInspectorPane(s.tree, sessionId);
      if (existing) {
        set(apply({ ...s, activeId: existing.id }));
        return existing.id;
      }
      const pane = makeInspectorPane(newId(), sessionId);
      // 检查器偏窄,按 3:1 分屏,正文仍占主要宽度
      const tree = splitWithPane(s.tree, paneId, 'right', pane, newId, [0.75, 0.25]);
      set(apply({ tree, tabOrder: paneIdsOf(tree), activeId: paneId }));
      return pane.id;
    },

    toggleInspector: (paneId) => {
      const s = get();
      const target = leavesOf(s.tree).find((n) => n.id === paneId);
      const sessionId = target?.pane.kind === 'session' ? target.pane.sessionId : null;
      if (!sessionId) return;
      const existing = findInspectorPane(s.tree, sessionId);
      if (existing) {
        get().closePane(existing.id);
        return;
      }
      get().openInspector(paneId);
    },

    openInspectorForSession: (sessionId) => {
      const s = get();
      const existing = findInspectorPane(s.tree, sessionId);
      const chatPane = leavesOf(s.tree).find(
        (n) => n.pane.kind === 'session' && n.pane.sessionId === sessionId,
      );
      // 只有「会话面板 + 检查器」都在当前树里才直接激活,避免只剩孤立检查器
      if (existing && chatPane) {
        set(apply({ ...s, activeId: existing.id }));
        return true;
      }
      // 优先恢复该会话记忆过的分屏,避免覆盖用户的工作区布局
      let tree = s.tree;
      let target = leavesOf(tree).find(
        (n) => n.pane.kind === 'session' && n.pane.sessionId === sessionId,
      );
      if (!target) {
        const remembered = layoutForSession(sessionId);
        const hit = remembered
          ? leavesOf(remembered.tree).find(
              (n) => n.pane.kind === 'session' && n.pane.sessionId === sessionId,
            )
          : null;
        if (remembered && hit) {
          get().restore({ ...remembered, activeId: hit.id });
          tree = get().tree;
          target = leavesOf(tree).find((n) => n.id === hit.id);
        }
      }
      if (!target) {
        // 工作区里没有该会话:用「会话 + 检查器」两栏作为起点
        const chat = makeSessionPane(newId(), sessionId);
        const inspector = makeInspectorPane(newId(), sessionId);
        const next = splitWithPane(
          makePaneNode(chat),
          chat.id,
          'right',
          inspector,
          newId,
          [0.75, 0.25],
        );
        set(apply({ tree: next, tabOrder: paneIdsOf(next), activeId: chat.id }));
        return true;
      }
      const pane = makeInspectorPane(newId(), sessionId);
      const next = splitWithPane(tree, target.id, 'right', pane, newId, [0.75, 0.25]);
      set(apply({ tree: next, tabOrder: paneIdsOf(next), activeId: target.id }));
      return true;
    },

    bindInspectorSession: (paneId, sessionId) => {
      const s = get();
      const pane = leavesOf(s.tree).find((n) => n.id === paneId)?.pane;
      if (!pane || pane.kind !== 'inspector') return;
      set(replacePane(s, paneId, makeInspectorPane(paneId, sessionId)));
    },

    snapToEdge: (paneId, edge) => {
      const s = get();
      if (!leavesOf(s.tree).some((n) => n.id === paneId)) return;
      const tree = snapPaneToEdge(s.tree, paneId, edge, newId);
      set(apply({ tree, tabOrder: paneIdsOf(tree), activeId: paneId }));
    },

    movePaneToEdge: (sourcePaneId, targetPaneId, edge) => {
      const s = get();
      const tree = movePaneInTree(s.tree, sourcePaneId, targetPaneId, edge, newId);
      if (tree === s.tree) return;
      const ids = paneIdsOf(tree);
      const order = s.tabOrder.filter((id) => ids.includes(id));
      for (const id of ids) if (!order.includes(id)) order.push(id);
      set(apply({ tree, tabOrder: order, activeId: sourcePaneId }));
    },

    resize: (splitId, sizes) => {
      const s = get();
      set(apply({ ...s, tree: setSplitSizes(s.tree, splitId, sizes) }));
    },

    restore: (snap) => {
      const ids = paneIdsOf(snap.tree);
      const tabOrder = snap.tabOrder.filter((id) => ids.includes(id));
      for (const id of ids) if (!tabOrder.includes(id)) tabOrder.push(id);
      const activeId = snap.activeId && ids.includes(snap.activeId)
        ? snap.activeId
        : (tabOrder[0] ?? null);
      set(apply({ tree: snap.tree, tabOrder, activeId }));
    },

    restoreForSession: (sessionId) => {
      const snap = layoutForSession(sessionId);
      if (!snap) return false;
      // 点击哪个会话就激活它所在的面板,而不是快照里的旧激活项;检查器面板不参与
      const target = leavesOf(snap.tree).find(
        (n) => n.pane.kind === 'session' && n.pane.sessionId === sessionId,
      );
      get().restore({ ...snap, activeId: target?.id ?? snap.activeId });
      return true;
    },
  };
});

export type { WorkspacePane };
