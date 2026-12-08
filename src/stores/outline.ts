//! R2 大纲面板状态:按会话持久化到 localStorage。

import { create } from 'zustand';
import { readJson, writeJson } from '../lib/persistJson';
import {
  insertNode,
  moveNode,
  newOutlineNode,
  removeNode,
  updateNode,
  type OutlineLevel,
  type OutlineNode,
} from '../lib/outline';

const KEY = (sid: string) => `outline.v1.${sid}`;

interface OutlineState {
  bySession: Record<string, OutlineNode[]>;
  load: (sessionId: string) => void;
  add: (sessionId: string, title: string, level?: OutlineLevel) => void;
  update: (
    sessionId: string,
    id: string,
    patch: Partial<Pick<OutlineNode, 'title' | 'level' | 'locked' | 'messageId' | 'deliverablePath'>>,
  ) => void;
  remove: (sessionId: string, id: string) => void;
  toggleLock: (sessionId: string, id: string) => void;
  move: (sessionId: string, id: string, dir: -1 | 1) => void;
  clear: (sessionId: string) => void;
}

function commit(
  set: (fn: (s: OutlineState) => Partial<OutlineState>) => void,
  sessionId: string,
  nodes: OutlineNode[],
): void {
  writeJson(KEY(sessionId), nodes);
  set((s) => ({ bySession: { ...s.bySession, [sessionId]: nodes } }));
}

export const useOutlineStore = create<OutlineState>((set, get) => ({
  bySession: {},
  load: (sessionId) => {
    if (get().bySession[sessionId]) return;
    const nodes = readJson<OutlineNode[]>(KEY(sessionId), []);
    set((s) => ({ bySession: { ...s.bySession, [sessionId]: nodes } }));
  },
  add: (sessionId, title, level = 1) => {
    const nodes = get().bySession[sessionId] ?? [];
    commit(set, sessionId, insertNode(nodes, newOutlineNode(title, level)));
  },
  update: (sessionId, id, patch) => {
    commit(set, sessionId, updateNode(get().bySession[sessionId] ?? [], id, patch));
  },
  remove: (sessionId, id) => {
    commit(set, sessionId, removeNode(get().bySession[sessionId] ?? [], id));
  },
  toggleLock: (sessionId, id) => {
    const nodes = get().bySession[sessionId] ?? [];
    const target = nodes.find((n) => n.id === id);
    if (!target) return;
    commit(set, sessionId, updateNode(nodes, id, { locked: !target.locked }));
  },
  move: (sessionId, id, dir) => {
    commit(set, sessionId, moveNode(get().bySession[sessionId] ?? [], id, dir));
  },
  clear: (sessionId) => commit(set, sessionId, []),
}));
