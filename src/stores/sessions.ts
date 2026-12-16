import { create } from 'zustand';
import * as ipc from '../lib/ipc';
import { forgetSessionLayout } from '../lib/workspace/sessionMemory';

interface SessionsState {
  sessions: ipc.SessionRow[];
  /** 已归档会话(侧栏「已归档」分组;与 sessions 互斥) */
  archived: ipc.SessionRow[];
  /** 是否已完成至少一次加载(用于区分「还没拉取」与「确实不存在」) */
  loaded: boolean;
  loading: boolean;
  refresh: () => Promise<void>;
  /** 批量归档(V41):仅隐藏,数据与属性保留 */
  archive: (ids: string[]) => Promise<void>;
  /** 批量恢复归档 */
  unarchive: (ids: string[]) => Promise<void>;
  /** 批量移入/移出项目 */
  setProjectMany: (ids: string[], projectId: string | null) => Promise<void>;
  /** 批量删除(含磁盘目录清理) */
  removeMany: (ids: string[]) => Promise<void>;
  create: (title: string, modelId: string, agentId?: string | null) => Promise<string>;
  rename: (id: string, title: string) => Promise<void>;
  remove: (id: string) => Promise<void>;
  setModel: (id: string, modelId: string) => Promise<void>;
  /** 更新对话内联网开关 */
  setWebSearch: (id: string, enabled: boolean) => Promise<void>;
  /** 更新记忆注入策略(D3.1) */
  setMemoryStrategy: (id: string, strategy: ipc.MemoryStrategy) => Promise<void>;
  /** 更新会话级工作台模式覆盖(D16) */
  setWorkbenchMode: (id: string, mode: ipc.WorkbenchMode) => Promise<void>;
  /** 更新会话级权限档覆盖(D11) */
  setPermissionMode: (id: string, mode: ipc.PermissionMode) => Promise<void>;
  /** 更新会话运行模式(V50):chat / task */
  setMode: (id: string, mode: ipc.ChatMode) => Promise<void>;
  /** 更新会话计划模式(D-05):开启后写/执行类工具被拒 */
  setPlanMode: (id: string, enabled: boolean) => Promise<void>;
  /** 置顶/取消置顶(V64 / P1-5):置顶后侧栏排最顶,重启保持 */
  setPinned: (id: string, pinned: boolean) => Promise<void>;
  /** 更新会话标签(V64 / P1-5):tags 为逗号分隔原始字符串 */
  setTags: (id: string, tags: string) => Promise<void>;
  /** 绑定/解绑会话的 Agent(B2;null 解绑,会同步记忆注入策略) */
  setAgent: (id: string, agentId: string | null) => Promise<void>;
  /** 切换会话激活分支(F4),并同步本地 sessions 状态 */
  setActiveBranch: (id: string, branchId: string) => Promise<void>;
  /** 把会话归入文件夹(P8);null = 移出文件夹 */
  setProject: (id: string, projectId: string | null) => Promise<void>;
  /** 仅当会话没有任何消息时删除(空对话默认不保留),返回是否已删 */
  removeIfEmpty: (id: string) => Promise<boolean>;
  /** 批量清理空会话(0 条消息且超过 grace 秒未更新) */
  pruneEmpty: (graceSecs?: number) => Promise<void>;
  /** 待预填到指定会话输入框的文本(消费后清空) */
  pendingComposer: { sessionId: string; text: string } | null;
  setPendingComposer: (p: { sessionId: string; text: string } | null) => void;
}

export const useSessionsStore = create<SessionsState>((set, get) => ({
  sessions: [],
  archived: [],
  loaded: false,
  loading: false,
  pendingComposer: null,
  setPendingComposer: (p) => set({ pendingComposer: p }),

  refresh: async () => {
    set({ loading: true });
    try {
      const [sessions, archived] = await Promise.all([ipc.listSessions(), ipc.listArchivedSessions()]);
      set({ sessions, archived });
      // 预热最近 5 个会话的消息(后台 fire-and-forget):
      // 用户在侧栏点击前数据已在内存,切会话「无感」。仅预热未加载的会话,store 内部已去重。
      setTimeout(() => {
        void import('./messages').then(({ useMessagesStore }) => {
          const msg = useMessagesStore.getState();
          sessions.slice(0, 5).forEach((s) => {
            const cached = msg.bySession[s.id];
            if (!cached || cached.length === 0) {
              void msg.load(s.id).catch(() => {});
            }
          });
        });
      }, 0);
    } finally {
      set({ loading: false, loaded: true });
    }
  },

  archive: async (ids) => {
    await ipc.setSessionsArchived(ids, true);
    await get().refresh();
  },

  unarchive: async (ids) => {
    await ipc.setSessionsArchived(ids, false);
    await get().refresh();
  },

  setProjectMany: async (ids, projectId) => {
    await ipc.setSessionsProject(ids, projectId);
    await get().refresh();
  },

  removeMany: async (ids) => {
    await ipc.deleteSessions(ids);
    ids.forEach(forgetSessionLayout);
    await get().refresh();
  },

  create: async (title, modelId, agentId) => {
    const { id } = await ipc.createSession(title, modelId, agentId);
    await get().refresh();
    return id;
  },

  rename: async (id, title) => {
    await ipc.renameSession(id, title);
    await get().refresh();
  },

  remove: async (id) => {
    await ipc.deleteSession(id);
    forgetSessionLayout(id);
    await get().refresh();
  },

  setModel: async (id, modelId) => {
    await ipc.setSessionModel(id, modelId);
    set((s) => ({
      sessions: s.sessions.map((x) => (x.id === id ? { ...x, model_id: modelId } : x)),
    }));
  },

  setWebSearch: async (id, enabled) => {
    await ipc.setSessionWebSearch(id, enabled);
    set((s) => ({
      sessions: s.sessions.map((x) => (x.id === id ? { ...x, web_search_enabled: enabled } : x)),
    }));
  },

  setMemoryStrategy: async (id, strategy) => {
    await ipc.setSessionMemoryStrategy(id, strategy);
    set((s) => ({
      sessions: s.sessions.map((x) => (x.id === id ? { ...x, memory_injection_strategy: strategy } : x)),
    }));
  },

  setWorkbenchMode: async (id, mode) => {
    await ipc.setSessionWorkbenchMode(id, mode);
    set((s) => ({
      sessions: s.sessions.map((x) => (x.id === id ? { ...x, workbench_mode: mode } : x)),
    }));
  },

  setPermissionMode: async (id, mode) => {
    await ipc.setSessionPermissionMode(id, mode);
    set((s) => ({
      sessions: s.sessions.map((x) => (x.id === id ? { ...x, permission_mode: mode } : x)),
    }));
  },

  setMode: async (id, mode) => {
    await ipc.setSessionMode(id, mode);
    set((s) => ({
      sessions: s.sessions.map((x) => (x.id === id ? { ...x, mode } : x)),
    }));
  },

  setPlanMode: async (id, enabled) => {
    await ipc.setSessionPlanMode(id, enabled);
    set((s) => ({
      sessions: s.sessions.map((x) => (x.id === id ? { ...x, plan_mode: enabled } : x)),
    }));
  },

  setPinned: async (id, pinned) => {
    await ipc.setSessionPinned(id, pinned);
    // 后端已按 pinned DESC 排序,前端整体重排:置顶项整体挪到列表顶部
    set((s) => {
      const updated = s.sessions.map((x) => (x.id === id ? { ...x, pinned } : x));
      updated.sort((a, b) => {
        if (a.pinned !== b.pinned) return a.pinned ? -1 : 1;
        return b.updated.localeCompare(a.updated);
      });
      return { sessions: updated };
    });
  },

  setTags: async (id, tags) => {
    await ipc.setSessionTags(id, tags);
    set((s) => ({
      sessions: s.sessions.map((x) => (x.id === id ? { ...x, tags } : x)),
    }));
  },

  setAgent: async (id, agentId) => {
    await ipc.setSessionAgent(id, agentId);
    await get().refresh();
  },

  setActiveBranch: async (id, branchId) => {
    await ipc.setActiveBranch(id, branchId);
    set((s) => ({
      sessions: s.sessions.map((x) => (x.id === id ? { ...x, active_branch: branchId } : x)),
    }));
  },

  setProject: async (id, projectId) => {
    await ipc.setSessionProject(id, projectId);
    set((s) => ({
      sessions: s.sessions.map((x) => (x.id === id ? { ...x, project_id: projectId } : x)),
    }));
  },

  removeIfEmpty: async (id) => {
    const deleted = await ipc.deleteSessionIfEmpty(id);
    if (deleted) {
      forgetSessionLayout(id);
      set((s) => ({ sessions: s.sessions.filter((x) => x.id !== id) }));
    }
    return deleted;
  },

  pruneEmpty: async (graceSecs) => {
    const ids = await ipc.pruneEmptySessions(graceSecs);
    if (ids.length > 0) {
      ids.forEach(forgetSessionLayout);
      set((s) => ({ sessions: s.sessions.filter((x) => !ids.includes(x.id)) }));
    }
  },
}));
