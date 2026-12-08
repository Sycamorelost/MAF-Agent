/**
 * 工作区面板模型:每格要么是会话、文件阅读器,要么是检查器。
 *
 * 布局本身由分割树(tree.ts)负责;这里只保留面板载体与构造函数,
 * 避免两套布局模型(6 宫格数组 / 分割树)同时存在。
 */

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
