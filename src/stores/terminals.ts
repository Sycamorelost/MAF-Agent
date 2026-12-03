//! 终端会话的跨组件存活状态。
//!
//! 为什么放在模块级而不是组件内:`TerminalPanel` 会随检查器收起/切页签/切项目
//! 卸载重挂。若把标签页状态放在组件里,重挂后 tabs 归零 → 又去 create 一个新
//! PTY,用户看到的就是"切走再回来命令行被清空"。
//!
//! 这里的键是"工作区键"(会话 id 优先,退回 cwd),同一键重挂时直接复用已有终端。

import { create } from 'zustand';

export interface TermTab {
  id: string;
  label: string;
  exited: boolean;
}

export interface WorkspaceTerminals {
  tabs: TermTab[];
  activeId: string | null;
  /** 已尝试过自动初始化,避免失败后无限重试 */
  initialized: boolean;
  counter: number;
}

interface TerminalsState {
  byKey: Record<string, WorkspaceTerminals | undefined>;
  ensure: (key: string) => WorkspaceTerminals;
  addTab: (key: string, id: string) => void;
  setActive: (key: string, id: string | null) => void;
  markExited: (key: string, id: string, code: number | null) => void;
  removeTab: (key: string, id: string) => void;
  markInitialized: (key: string) => void;
  /** 用后端真实存活列表对齐本地标签(切回项目时避免新建) */
  adopt: (key: string, live: { id: string; shell: string; exit_code: number | null }[]) => void;
  resetKey: (key: string) => void;
}

const EMPTY: WorkspaceTerminals = {
  tabs: [],
  activeId: null,
  initialized: false,
  counter: 0,
};

export const useTerminalsStore = create<TerminalsState>((set, get) => ({
  byKey: {},

  ensure: (key) => get().byKey[key] ?? EMPTY,

  addTab: (key, id) =>
    set((s) => {
      const cur = s.byKey[key] ?? EMPTY;
      const counter = cur.counter + 1;
      return {
        byKey: {
          ...s.byKey,
          [key]: {
            ...cur,
            counter,
            tabs: [...cur.tabs, { id, label: `终端 ${counter}`, exited: false }],
            activeId: id,
            initialized: true,
          },
        },
      };
    }),

  setActive: (key, id) =>
    set((s) => {
      const cur = s.byKey[key] ?? EMPTY;
      return { byKey: { ...s.byKey, [key]: { ...cur, activeId: id } } };
    }),

  markExited: (key, id, code) =>
    set((s) => {
      const cur = s.byKey[key] ?? EMPTY;
      return {
        byKey: {
          ...s.byKey,
          [key]: {
            ...cur,
            tabs: cur.tabs.map((t) =>
              // 退出事件可能来两次(监视线程 + 用户点停止),标签只追加一次
              t.id === id && !t.exited
                ? { ...t, exited: true, label: `${t.label} · 退出${code ?? ''}` }
                : t,
            ),
          },
        },
      };
    }),

  removeTab: (key, id) =>
    set((s) => {
      const cur = s.byKey[key] ?? EMPTY;
      const tabs = cur.tabs.filter((t) => t.id !== id);
      const activeId =
        cur.activeId === id ? (tabs.length > 0 ? tabs[tabs.length - 1].id : null) : cur.activeId;
      return { byKey: { ...s.byKey, [key]: { ...cur, tabs, activeId } } };
    }),

  markInitialized: (key) =>
    set((s) => {
      const cur = s.byKey[key] ?? EMPTY;
      return { byKey: { ...s.byKey, [key]: { ...cur, initialized: true } } };
    }),

  adopt: (key, live) =>
    set((s) => {
      const cur = s.byKey[key] ?? EMPTY;
      if (live.length === 0) {
        return { byKey: { ...s.byKey, [key]: { ...cur, initialized: true } } };
      }
      // 保留已有标签顺序;把后端仍存活但本地没有的补进来
      const known = new Set(cur.tabs.map((t) => t.id));
      const merged = [...cur.tabs];
      let counter = cur.counter;
      for (const l of live) {
        if (known.has(l.id)) continue;
        known.add(l.id); // 后端的存活列表本身可能有重复,这里同步去重
        counter += 1;
        merged.push({ id: l.id, label: `终端 ${counter}`, exited: l.exit_code !== null });
      }
      const aliveIds = new Set(live.map((l) => l.id));
      // 后端已不存在且本地仍标记存活的标签,标记为退出而不是悄悄消失
      const fixed = merged.map((t) =>
        !aliveIds.has(t.id) && !t.exited ? { ...t, exited: true } : t,
      );
      const activeId =
        cur.activeId && fixed.some((t) => t.id === cur.activeId)
          ? cur.activeId
          : (fixed.find((t) => !t.exited)?.id ?? fixed[fixed.length - 1]?.id ?? null);
      return {
        byKey: { ...s.byKey, [key]: { ...cur, tabs: fixed, activeId, counter, initialized: true } },
      };
    }),

  resetKey: (key) =>
    set((s) => {
      const next = { ...s.byKey };
      delete next[key];
      return { byKey: next };
    }),
}));

/** 工作区键:优先会话 id(同会话切页签/切面板都能复用),否则用 cwd。 */
export function workspaceKey(sessionId?: string | null, cwd?: string | null): string {
  if (sessionId) return `s:${sessionId}`;
  if (cwd) return `w:${cwd}`;
  return 'default';
}
