import { create } from 'zustand';
import type { ChatMode } from '../lib/ipc';

/**
 * 会话生效的运行模式(V50)。
 *
 * 事实源是 `sessions.mode`(空串 = 未显式选择);本 store 只做会话级内存镜像,
 * 用于切换后立即生效,避免等 sessions 列表刷新才更新工具条。
 */
export function resolveMode(
  stored: ChatMode | '' | null | undefined,
  hasWorkspace: boolean,
): ChatMode {
  if (stored === 'chat' || stored === 'task') return stored;
  return hasWorkspace ? 'task' : 'chat';
}

interface ModeState {
  bySession: Record<string, ChatMode>;
  /** 首次进入会话时初始化(已存在则不覆盖,保留用户本次切换) */
  init: (sessionId: string, mode: ChatMode) => void;
  set: (sessionId: string, mode: ChatMode) => void;
}

export const useModeStore = create<ModeState>((set, get) => ({
  bySession: {},
  init: (sessionId, mode) => {
    if (get().bySession[sessionId]) return;
    set((s) => ({ bySession: { ...s.bySession, [sessionId]: mode } }));
  },
  set: (sessionId, mode) =>
    set((s) => ({ bySession: { ...s.bySession, [sessionId]: mode } })),
}));
