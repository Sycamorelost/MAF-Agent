//! R5 里程碑状态:按会话持久化;截止时间就是里程碑自身的 due 字段。

import { create } from 'zustand';
import { readJson, writeJson } from '../lib/persistJson';
import { newMilestone, normalizeDue, type Milestone } from '../lib/milestones';

const KEY = (sid: string) => `milestones.v1.${sid}`;

interface MilestoneState {
  bySession: Record<string, Milestone[]>;
  load: (sessionId: string) => void;
  add: (sessionId: string, title: string, due?: string | null) => void;
  update: (sessionId: string, id: string, patch: Partial<Pick<Milestone, 'title' | 'due' | 'done'>>) => void;
  remove: (sessionId: string, id: string) => void;
  toggle: (sessionId: string, id: string) => void;
  /** 从计划任务导入(按任务标题去重),截止时间留空由用户填 */
  importTasks: (sessionId: string, titles: string[]) => number;
}

function commit(
  set: (fn: (s: MilestoneState) => Partial<MilestoneState>) => void,
  sessionId: string,
  list: Milestone[],
): void {
  writeJson(KEY(sessionId), list);
  set((s) => ({ bySession: { ...s.bySession, [sessionId]: list } }));
}

export const useMilestonesStore = create<MilestoneState>((set, get) => ({
  bySession: {},
  load: (sessionId) => {
    if (get().bySession[sessionId]) return;
    const list = readJson<Milestone[]>(KEY(sessionId), []);
    set((s) => ({ bySession: { ...s.bySession, [sessionId]: list } }));
  },
  add: (sessionId, title, due = null) => {
    const list = get().bySession[sessionId] ?? [];
    commit(set, sessionId, [...list, newMilestone(title, due)]);
  },
  update: (sessionId, id, patch) => {
    const list = get().bySession[sessionId] ?? [];
    commit(
      set,
      sessionId,
      list.map((m) =>
        m.id === id
          ? { ...m, ...patch, due: patch.due !== undefined ? normalizeDue(patch.due) : m.due }
          : m,
      ),
    );
  },
  remove: (sessionId, id) => {
    commit(set, sessionId, (get().bySession[sessionId] ?? []).filter((m) => m.id !== id));
  },
  toggle: (sessionId, id) => {
    const list = get().bySession[sessionId] ?? [];
    commit(set, sessionId, list.map((m) => (m.id === id ? { ...m, done: !m.done } : m)));
  },
  importTasks: (sessionId, titles) => {
    const list = get().bySession[sessionId] ?? [];
    const exists = new Set(list.map((m) => m.title));
    const added: Milestone[] = [];
    for (const title of titles) {
      if (exists.has(title)) continue;
      exists.add(title);
      added.push(newMilestone(title));
    }
    if (added.length > 0) commit(set, sessionId, [...list, ...added]);
    return added.length;
  },
}));
