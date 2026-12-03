/**
 * 工作区面板模型:每格要么是会话、文件阅读器,要么是检查器。
 *
 * 全部是纯函数 + 显式 id 生成器,便于单测;真正的持久化在 stores/workspace.ts。
 */

import {
  cellsOf,
  layoutById,
  nextLayoutWithMore,
  type LayoutId,
} from './layouts';

export type PaneKind = 'session' | 'doc' | 'inspector';

export interface DocRef {
  /** 绝对路径,或相对会话工作区根的产物路径 */
  path: string;
  name: string;
  sessionId: string | null;
}

export interface WorkspacePane {
  id: string;
  kind: PaneKind;
  /** kind==='session' | 'inspector' 时绑定的会话;null 表示该格还没选会话 */
  sessionId: string | null;
  /** kind==='doc' 时打开的文件 */
  doc: DocRef | null;
}

export interface WorkspaceSnapshot {
  layout: LayoutId;
  panes: WorkspacePane[];
  active: number;
}

export const WORKSPACE_KEY = 'workspace-state';

export function makeSessionPane(id: string, sessionId: string | null = null): WorkspacePane {
  return { id, kind: 'session', sessionId, doc: null };
}

export function makeDocPane(id: string, doc: DocRef): WorkspacePane {
  return { id, kind: 'doc', sessionId: null, doc };
}

/** 检查器面板:绑定某个会话,展示该会话的工具流水/终端/运行/计划/性能。 */
export function makeInspectorPane(id: string, sessionId: string): WorkspacePane {
  return { id, kind: 'inspector', sessionId, doc: null };
}

/** 面板数量跟随布局增删;已有面板保留。 */
export function resizePanes(
  layout: LayoutId,
  panes: WorkspacePane[],
  newId: () => string,
): WorkspacePane[] {
  const n = cellsOf(layoutById(layout)).length;
  const out = panes.slice(0, n);
  while (out.length < n) out.push(makeSessionPane(newId()));
  return out;
}

function clampActive(active: number, length: number): number {
  if (length <= 0) return 0;
  return Math.min(Math.max(active, 0), length - 1);
}

/**
 * 打开文档时的决策(纯函数):
 * 1. 同一文件已打开 → 只激活;
 * 2. 有空会话格 → 填入该格;
 * 3. 布局还能扩 → 升一档布局并在新格打开;
 * 4. 已满 → 替换当前激活格。
 */
export function planOpenDoc(
  snap: WorkspaceSnapshot,
  doc: DocRef,
  newId: () => string,
): WorkspaceSnapshot {
  const same = snap.panes.findIndex((p) => p.kind === 'doc' && p.doc?.path === doc.path);
  if (same >= 0) return { ...snap, active: same };

  const empty = snap.panes.findIndex((p) => p.kind === 'session' && !p.sessionId);
  if (empty >= 0) {
    return {
      ...snap,
      active: empty,
      panes: snap.panes.map((p, i) => (i === empty ? makeDocPane(p.id, doc) : p)),
    };
  }

  const next = nextLayoutWithMore(snap.layout);
  if (next !== snap.layout) {
    const panes = resizePanes(next, snap.panes, newId);
    const idx = snap.panes.length;
    panes[idx] = makeDocPane(panes[idx]?.id ?? newId(), doc);
    return { layout: next, panes, active: idx };
  }

  const idx = clampActive(snap.active, snap.panes.length);
  return {
    ...snap,
    active: idx,
    panes: snap.panes.map((p, i) => (i === idx ? makeDocPane(p.id, doc) : p)),
  };
}

/** 关闭某格:文档格与空会话格都退回「未选会话」的会话格。 */
export function clearPane(panes: WorkspacePane[], index: number): WorkspacePane[] {
  return panes.map((p, i) => (i === index ? makeSessionPane(p.id) : p));
}

/** 读取持久化状态:任何非法输入都回落到单栏单格。 */
export function parseWorkspace(
  raw: string | null | undefined,
  newId: () => string,
): WorkspaceSnapshot {
  const fallback: WorkspaceSnapshot = {
    layout: 'single',
    panes: [makeSessionPane(newId())],
    active: 0,
  };
  if (!raw) return fallback;
  try {
    const v = JSON.parse(raw) as { layout?: unknown; panes?: unknown; active?: unknown };
    const layout = layoutById(typeof v.layout === 'string' ? v.layout : null).id;
    const panes: WorkspacePane[] = Array.isArray(v.panes)
      ? v.panes.map((item) => {
          const p = item as Partial<WorkspacePane>;
          const doc = p.doc && typeof p.doc.path === 'string'
            ? {
                path: p.doc.path,
                name: typeof p.doc.name === 'string' ? p.doc.name : p.doc.path,
                sessionId: typeof p.doc.sessionId === 'string' ? p.doc.sessionId : null,
              }
            : null;
          if (p.kind === 'doc' && doc) return makeDocPane(String(p.id || newId()), doc);
          return makeSessionPane(
            String(p.id || newId()),
            typeof p.sessionId === 'string' ? p.sessionId : null,
          );
        })
      : [];
    const sized = resizePanes(layout, panes, newId);
    return { layout, panes: sized, active: clampActive(Number(v.active) || 0, sized.length) };
  } catch {
    return fallback;
  }
}

export function serializeWorkspace(snap: WorkspaceSnapshot): string {
  return JSON.stringify({ layout: snap.layout, panes: snap.panes, active: snap.active });
}
