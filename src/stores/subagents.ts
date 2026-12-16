import { create } from 'zustand';
import type { SubagentEvent } from '../lib/ipc';
import { TERMINAL_SUBAGENT_SET } from '../lib/subagentTerminals';

export interface SubagentTask extends SubagentEvent {
  /** 前端首次收到该任务的顺序,仅用于稳定排序,不进入后端契约。 */
  firstSeen: number;
  /** 最近 50 条动作变化,供卡片展开查看;正文只保留当前动作。 */
  history: string[];
}

let sequence = 0;

/** R4:终态集合已迁移到 `lib/subagentTerminals.ts`,此处仅作别名避免大范围改引用。 */
const TERMINAL_STATUSES = TERMINAL_SUBAGENT_SET;

interface SubagentState {
  bySession: Record<string, Record<string, SubagentTask> | undefined>;
  upsert: (sessionId: string, event: SubagentEvent) => void;
  clear: (sessionId: string) => void;
}

/** 子代理任务树:快照可重复应用,chat_run_state 重放时天然幂等。
 *
 * 性能关键:每轮子代理在执行期间会发几十到上百条 SubagentEvent(current_action 心跳、
 * 工具进度、状态迁移等),每次都 set 新对象引用会让 Zustand 重渲染整条 AssistantTimeline。
 * 这里采取两条节流:
 *   1. 终态锁定:一旦任务进入 completed / failed / cancelled / partial,后续事件直接丢弃;
 *   2. 等态短路:新事件与已存任务完全一致时,直接返回 state 不触发 zustand 更新。
 *
 * 终态信息最终由 delegate/spawn_agents 的 maf-tool 围栏 JSON 持久化,
 * 历史消息重开时 AssistantTimeline 优先解析围栏快照,live store 只在当前流式回复生效。
 */
export const useSubagentsStore = create<SubagentState>((set) => ({
  bySession: {},
  upsert: (sessionId, event) =>
    set((state) => {
      const current = state.bySession[sessionId] ?? {};
      const previous = current[event.task_id];

      // 1) 终态锁定:已结束的任务不再接收后续事件。
      if (previous && TERMINAL_STATUSES.has(previous.status)) {
        return state;
      }

      const action = event.current_action?.trim();
      const prevAction = previous?.current_action?.trim();

      // 2) 等态短路:什么都没变就不创建新引用。
      if (
        previous &&
        event.status === previous.status &&
        action === prevAction &&
        event.elapsed_ms === previous.elapsed_ms &&
        JSON.stringify(event.receipt ?? null) === JSON.stringify(previous.receipt ?? null)
      ) {
        return state;
      }

      const history =
        action && action !== prevAction
          ? [...(previous?.history ?? []), action].slice(-50)
          : (previous?.history ?? []);

      return {
        bySession: {
          ...state.bySession,
          [sessionId]: {
            ...current,
            [event.task_id]: {
              ...event,
              firstSeen: previous?.firstSeen ?? ++sequence,
              history,
            },
          },
        },
      };
    }),
  clear: (sessionId) =>
    set((state) => {
      if (!(sessionId in state.bySession)) return state;
      const bySession = { ...state.bySession };
      delete bySession[sessionId];
      return { bySession };
    }),
}));
