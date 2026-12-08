//! R1 当前会话选中的场景:决定交付清单的必备项。
//! 应用动作(写待办)在组件里调用 todoAppend,store 只保存选择,保持可测。

import { create } from 'zustand';
import { readJson, writeJson } from '../lib/persistJson';
import { findScenario, type ScenarioId } from '../lib/scenarios/presets';

const KEY = (sid: string) => `scenario.v1.${sid}`;

interface ScenarioState {
  bySession: Record<string, ScenarioId>;
  load: (sessionId: string) => void;
  select: (sessionId: string, id: ScenarioId) => void;
  clear: (sessionId: string) => void;
}

export const useScenarioStore = create<ScenarioState>((set, get) => ({
  bySession: {},
  load: (sessionId) => {
    if (get().bySession[sessionId]) return;
    const saved = readJson<ScenarioId | ''>(KEY(sessionId), '');
    if (saved && findScenario(saved)) {
      set((s) => ({ bySession: { ...s.bySession, [sessionId]: saved } }));
    }
  },
  select: (sessionId, id) => {
    writeJson(KEY(sessionId), id);
    set((s) => ({ bySession: { ...s.bySession, [sessionId]: id } }));
  },
  clear: (sessionId) => {
    writeJson(KEY(sessionId), '');
    set((s) => {
      const next = { ...s.bySession };
      delete next[sessionId];
      return { bySession: next };
    });
  },
}));
