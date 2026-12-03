/**
 * 工作区分割树:把「6 档固定宫格」升级为可序列化的树。
 *
 * 叶子是面板(会话 / 文件阅读器),内部节点是横向(row)或纵向(column)分割。
 * 全部操作都是纯函数,便于单测;持久化与状态管理在 stores/workspace.ts。
 */

import { cellsOf, layoutById, type LayoutId } from './layouts';
import { makeSessionPane, type DocRef, type WorkspacePane } from './panes';

export type SplitEdge = 'left' | 'right' | 'top' | 'bottom';

export interface PaneNode {
  type: 'pane';
  id: string;
  pane: WorkspacePane;
}

export interface SplitNode {
  type: 'split';
  id: string;
  direction: 'row' | 'column';
  /** 与 children 等长,归一化后和为 1 */
  sizes: number[];
  children: TreeNode[];
}

export type TreeNode = PaneNode | SplitNode;

export const WORKSPACE_KEY_V2 = 'workspace-state';
const VERSION = 2;

/** 归一化比例:过滤非法值,全零时均分。 */
export function normalizeSizes(sizes: number[], count: number): number[] {
  const raw = Array.from({ length: count }, (_, i) => {
    const v = sizes[i];
    return Number.isFinite(v) && v > 0 ? v : 0;
  });
  const sum = raw.reduce((a, b) => a + b, 0);
  if (sum <= 0) return Array.from({ length: count }, () => 1 / count);
  return raw.map((v) => v / sum);
}

export function makePaneNode(pane: WorkspacePane): PaneNode {
  return { type: 'pane', id: pane.id, pane };
}

function splitNode(direction: 'row' | 'column', children: TreeNode[], weights: number[]): SplitNode {
  const id = `split-${children.map((c) => c.id).join('-')}`;
  return { type: 'split', id, direction, sizes: normalizeSizes(weights, children.length), children };
}

/** 按阅读顺序取全部叶子。 */
export function leavesOf(node: TreeNode): PaneNode[] {
  if (node.type === 'pane') return [node];
  return node.children.flatMap(leavesOf);
}

export function paneIdsOf(node: TreeNode): string[] {
  return leavesOf(node).map((p) => p.id);
}

export function findPaneNode(node: TreeNode, paneId: string): PaneNode | null {
  if (node.type === 'pane') return node.id === paneId ? node : null;
  for (const child of node.children) {
    const hit = findPaneNode(child, paneId);
    if (hit) return hit;
  }
  return null;
}

/** 替换某个叶子的面板载荷(绑定会话 / 打开文件 / 清空),保持树结构不变。 */
export function updatePanePayload(
  node: TreeNode,
  paneId: string,
  pane: WorkspacePane,
): TreeNode {
  if (node.type === 'pane') {
    return node.id === paneId ? { type: 'pane', id: node.id, pane } : node;
  }
  return { ...node, children: node.children.map((c) => updatePanePayload(c, paneId, pane)) };
}

/** 删除叶子并折叠只剩一个子节点的分割。整棵树被删空时返回 null。 */
export function removePaneNode(node: TreeNode, paneId: string): TreeNode | null {
  if (node.type === 'pane') return node.id === paneId ? null : node;
  const children: TreeNode[] = [];
  const sizes: number[] = [];
  node.children.forEach((child, i) => {
    const next = removePaneNode(child, paneId);
    if (!next) return;
    children.push(next);
    sizes.push(node.sizes[i] ?? 1);
  });
  if (children.length === 0) return null;
  if (children.length === 1) return children[0];
  return { ...node, sizes: normalizeSizes(sizes, children.length), children };
}

/** 把某个叶子替换为「原叶子 + 新面板」的分割,新面板放在指定一侧。 */
export function splitWithPane(
  node: TreeNode,
  targetPaneId: string,
  edge: SplitEdge,
  newPane: WorkspacePane,
  newId: () => string,
  /** 新面板与目标面板的初始占比;默认各半 */
  weights: [number, number] = [0.5, 0.5],
): TreeNode {
  if (node.type === 'pane') {
    if (node.id !== targetPaneId) return node;
    const horizontal = edge === 'left' || edge === 'right';
    const before = edge === 'left' || edge === 'top';
    const children = before
      ? [makePaneNode(newPane), node]
      : [node, makePaneNode(newPane)];
    return {
      type: 'split',
      id: newId(),
      direction: horizontal ? 'row' : 'column',
      sizes: normalizeSizes(weights, 2),
      children,
    };
  }
  return {
    ...node,
    children: node.children.map((c) => splitWithPane(c, targetPaneId, edge, newPane, newId, weights)),
  };
}

/** 找出绑定指定会话的检查器面板(同一会话只保留一个)。 */
export function findInspectorPane(node: TreeNode, sessionId: string): PaneNode | null {
  return (
    leavesOf(node).find(
      (n) => n.pane.kind === 'inspector' && n.pane.sessionId === sessionId,
    ) ?? null
  );
}

/**
 * 把某个面板「吸附」到边缘:面板留在指定一侧,另一侧留给新的空会话面板。
 * 对应「单会话按住标题栏拖到窗口边缘变成双栏」。
 */
export function snapPaneToEdge(
  node: TreeNode,
  paneId: string,
  edge: SplitEdge,
  newId: () => string,
): TreeNode {
  const opposite: SplitEdge =
    edge === 'left' ? 'right' : edge === 'right' ? 'left' : edge === 'top' ? 'bottom' : 'top';
  const empty = makeSessionPane(newId());
  return splitWithPane(node, paneId, opposite, empty, newId);
}

/** 设置某个分割节点的比例(拖动分割线)。 */
export function setSplitSizes(node: TreeNode, splitId: string, sizes: number[]): TreeNode {
  if (node.type === 'pane') return node;
  if (node.id === splitId) {
    return { ...node, sizes: normalizeSizes(sizes, node.children.length) };
  }
  return { ...node, children: node.children.map((c) => setSplitSizes(c, splitId, sizes)) };
}

/**
 * 把 source 面板移动到 target 面板的指定一侧(标签 / 标题栏拖拽分屏)。
 * 源面板从原位置移除,原分割随之折叠;目标不变时退化为原地吸附。
 */
export function movePaneToEdge(
  node: TreeNode,
  sourcePaneId: string,
  targetPaneId: string,
  edge: SplitEdge,
  newId: () => string,
): TreeNode {
  if (sourcePaneId === targetPaneId) return snapPaneToEdge(node, targetPaneId, edge, newId);
  const source = findPaneNode(node, sourcePaneId);
  if (!source) return node;
  const reduced = removePaneNode(node, sourcePaneId);
  if (!reduced) return node;
  if (!findPaneNode(reduced, targetPaneId)) return node;
  return splitWithPane(reduced, targetPaneId, edge, source.pane, newId);
}

/** 预设布局 → 等价树;格子不足时补空会话面板。 */
export function presetTree(
  layoutId: LayoutId,
  panes: WorkspacePane[],
  newId: () => string,
): TreeNode {
  const count = cellsOf(layoutById(layoutId)).length;
  const list = Array.from({ length: count }, (_, i) => panes[i] ?? makeSessionPane(newId()));
  const leaf = (i: number) => makePaneNode(list[i]);
  switch (layoutId) {
    case 'split':
      return splitNode('row', [leaf(0), leaf(1)], [1, 1]);
    case 'triple':
      return splitNode('row', [leaf(0), leaf(1), leaf(2)], [1, 1, 1]);
    case 'main-side':
      return splitNode('row', [leaf(0), splitNode('column', [leaf(1), leaf(2)], [1, 1])], [1.6, 1]);
    case 'grid4':
      return splitNode(
        'column',
        [
          splitNode('row', [leaf(0), leaf(1)], [1, 1]),
          splitNode('row', [leaf(2), leaf(3)], [1, 1]),
        ],
        [1, 1],
      );
    case 'six':
      return splitNode(
        'column',
        [
          splitNode('row', [leaf(0), leaf(1), leaf(2)], [1, 1, 1]),
          splitNode('row', [leaf(3), leaf(4), leaf(5)], [1, 1, 1]),
        ],
        [1, 1],
      );
    default:
      return leaf(0);
  }
}

export interface WorkspaceSnapshotV2 {
  tree: TreeNode;
  /** 标签顺序(全局),与树叶子集合一致 */
  tabOrder: string[];
  activeId: string | null;
}

export function serializeWorkspaceV2(snap: WorkspaceSnapshotV2): string {
  return JSON.stringify({ v: VERSION, ...snap });
}

/** 递归校验持久化树:非法节点丢弃,比例归一化,id 去重。 */
function parseNode(raw: unknown, seen: Set<string>): TreeNode | null {
  if (!raw || typeof raw !== 'object') return null;
  const n = raw as Record<string, unknown>;
  if (n.type === 'pane') {
    const p = n.pane as Record<string, unknown> | undefined;
    const id = typeof n.id === 'string' && n.id ? n.id : null;
    if (!id || !p || seen.has(id)) return null;
    seen.add(id);
    const doc = parseDoc(p.doc);
    if (p.kind === 'doc' && doc) {
      return { type: 'pane', id, pane: { id, kind: 'doc', sessionId: null, doc } };
    }
    const sessionId = typeof p.sessionId === 'string' ? p.sessionId : null;
    // 检查器必须绑定会话;无会话的旧数据/损坏数据回落为会话面板,避免出现空壳面板
    if (p.kind === 'inspector' && sessionId) {
      return { type: 'pane', id, pane: { id, kind: 'inspector', sessionId, doc: null } };
    }
    return { type: 'pane', id, pane: { id, kind: 'session', sessionId, doc: null } };
  }
  if (n.type !== 'split' || !Array.isArray(n.children)) return null;
  const children = (n.children as unknown[])
    .map((c) => parseNode(c, seen))
    .filter((c): c is TreeNode => !!c);
  if (children.length === 0) return null;
  if (children.length === 1) return children[0];
  const direction = n.direction === 'column' ? 'column' : 'row';
  const rawSizes = Array.isArray(n.sizes) ? (n.sizes as number[]) : [];
  return {
    type: 'split',
    id: typeof n.id === 'string' && n.id ? n.id : `split-${children.map((c) => c.id).join('-')}`,
    direction,
    sizes: normalizeSizes(rawSizes, children.length),
    children,
  };
}

function parseDoc(raw: unknown): DocRef | null {
  if (!raw || typeof raw !== 'object') return null;
  const d = raw as Record<string, unknown>;
  if (typeof d.path !== 'string' || !d.path) return null;
  return {
    path: d.path,
    name: typeof d.name === 'string' && d.name ? d.name : d.path,
    sessionId: typeof d.sessionId === 'string' ? d.sessionId : null,
  };
}

/** v1(6 宫格 + panes 数组) → v2 分割树。 */
function migrateV1(raw: Record<string, unknown>, newId: () => string): WorkspaceSnapshotV2 {
  const layout = layoutById(typeof raw.layout === 'string' ? raw.layout : null).id;
  const panes: WorkspacePane[] = Array.isArray(raw.panes)
    ? (raw.panes as unknown[]).map((item) => {
        const p = (item ?? {}) as Record<string, unknown>;
        const id = typeof p.id === 'string' && p.id ? p.id : newId();
        const doc = parseDoc(p.doc);
        if (p.kind === 'doc' && doc) {
          return { id, kind: 'doc' as const, sessionId: null, doc };
        }
        return makeSessionPane(id, typeof p.sessionId === 'string' ? p.sessionId : null);
      })
    : [];
  const tree = presetTree(layout, panes, newId);
  const order = paneIdsOf(tree);
  const activeIdx = Number(raw.active);
  const activeId = order[Number.isFinite(activeIdx) ? Math.min(Math.max(activeIdx, 0), order.length - 1) : 0] ?? null;
  return { tree, tabOrder: order, activeId };
}

/** 读取持久化状态:支持 v2 与 v1 迁移;任何非法输入回落到单栏空会话。 */
export function parseWorkspaceV2(
  raw: string | null | undefined,
  newId: () => string,
): WorkspaceSnapshotV2 {
  const fallback = (): WorkspaceSnapshotV2 => {
    const pane = makeSessionPane(newId());
    return { tree: makePaneNode(pane), tabOrder: [pane.id], activeId: pane.id };
  };
  if (!raw) return fallback();
  let obj: Record<string, unknown>;
  try {
    obj = JSON.parse(raw) as Record<string, unknown>;
  } catch {
    return fallback();
  }
  if (!obj || (obj.v !== VERSION && !('tree' in obj))) {
    try {
      return migrateV1(obj ?? {}, newId);
    } catch {
      return fallback();
    }
  }
  const seen = new Set<string>();
  const tree = parseNode(obj.tree, seen);
  if (!tree) return fallback();
  const ids = paneIdsOf(tree);
  const stored = Array.isArray(obj.tabOrder) ? (obj.tabOrder as unknown[]).filter((x): x is string => typeof x === 'string') : [];
  // 只保留仍然存在的叶子,缺失的按树顺序补到末尾
  const tabOrder = stored.filter((id) => ids.includes(id));
  for (const id of ids) if (!tabOrder.includes(id)) tabOrder.push(id);
  const activeId = typeof obj.activeId === 'string' && ids.includes(obj.activeId)
    ? obj.activeId
    : (tabOrder[0] ?? null);
  return { tree, tabOrder, activeId };
}

/** 数组内移动(标签拖拽排序)。 */
export function moveId(order: string[], fromId: string, toId: string): string[] {
  const from = order.indexOf(fromId);
  const to = order.indexOf(toId);
  if (from < 0 || to < 0 || from === to) return order;
  const next = [...order];
  const [item] = next.splice(from, 1);
  next.splice(to, 0, item);
  return next;
}
