//! R3 证据表状态:按会话持久化,与大纲共用 localStorage 策略。

import { create } from 'zustand';
import { readJson, writeJson } from '../lib/persistJson';
import {
  newEvidence,
  updateEvidence,
  type EvidenceEntry,
} from '../lib/evidence';

const KEY = (sid: string) => `evidence.v1.${sid}`;

interface EvidenceState {
  bySession: Record<string, EvidenceEntry[]>;
  load: (sessionId: string) => void;
  add: (sessionId: string, claim: string, source: string, url?: string) => void;
  update: (
    sessionId: string,
    id: string,
    patch: Partial<Pick<EvidenceEntry, 'claim' | 'source' | 'url' | 'note'>>,
  ) => void;
  remove: (sessionId: string, id: string) => void;
  clear: (sessionId: string) => void;
}

function commit(
  set: (fn: (s: EvidenceState) => Partial<EvidenceState>) => void,
  sessionId: string,
  list: EvidenceEntry[],
): void {
  writeJson(KEY(sessionId), list);
  set((s) => ({ bySession: { ...s.bySession, [sessionId]: list } }));
}

export const useEvidenceStore = create<EvidenceState>((set, get) => ({
  bySession: {},
  load: (sessionId) => {
    if (get().bySession[sessionId]) return;
    const list = readJson<EvidenceEntry[]>(KEY(sessionId), []);
    set((s) => ({ bySession: { ...s.bySession, [sessionId]: list } }));
  },
  add: (sessionId, claim, source, url = '') => {
    const list = get().bySession[sessionId] ?? [];
    commit(set, sessionId, [...list, newEvidence(claim, source, url)]);
  },
  update: (sessionId, id, patch) => {
    commit(set, sessionId, updateEvidence(get().bySession[sessionId] ?? [], id, patch));
  },
  remove: (sessionId, id) => {
    commit(set, sessionId, (get().bySession[sessionId] ?? []).filter((e) => e.id !== id));
  },
  clear: (sessionId) => commit(set, sessionId, []),
}));
