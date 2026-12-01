import { create } from 'zustand';

/** 单个会话当前正在执行的工具(工具结束即清除,由 maf-tool 卡片接管展示)。 */
export interface ToolActivity {
  toolCallId: string;
  tool: string;
  server: string;
  /** 参数 JSON 摘要(已截断) */
  args: string | null;
  /** 活动开始时间(Date.now()) */
  startedAt: number;
  /** 最近一次 heartbeat 上报的耗时 */
  elapsedMs: number | null;
  /** 实时输出最后一行(≤300 字符) */
  lastLine: string | null;
}

interface ToolActivityState {
  bySession: Record<string, ToolActivity | undefined>;
  start: (sessionId: string, a: Omit<ToolActivity, 'startedAt' | 'elapsedMs' | 'lastLine'>) => void;
  progress: (sessionId: string, toolCallId: string, chunk: string) => void;
  heartbeat: (sessionId: string, elapsedMs: number) => void;
  clear: (sessionId: string) => void;
}

const MAX_LINE = 300;

/** 取 chunk 中最后一个非空行,折叠空白并截断到 300 字符。 */
function lastLineOf(chunk: string): string | null {
  const line = chunk
    .split(/\r?\n/)
    .filter((l) => l.trim())
    .pop();
  if (!line) return null;
  const text = line.trim().replace(/\s+/g, ' ');
  return text.length > MAX_LINE ? text.slice(0, MAX_LINE) : text;
}

export const useToolActivityStore = create<ToolActivityState>((set) => ({
  bySession: {},
  start: (sessionId, a) =>
    set((s) => ({
      bySession: {
        ...s.bySession,
        [sessionId]: { ...a, startedAt: Date.now(), elapsedMs: null, lastLine: null },
      },
    })),
  progress: (sessionId, toolCallId, chunk) =>
    set((s) => {
      const cur = s.bySession[sessionId];
      if (!cur || cur.toolCallId !== toolCallId) return s;
      const lastLine = lastLineOf(chunk);
      if (!lastLine) return s;
      return { bySession: { ...s.bySession, [sessionId]: { ...cur, lastLine } } };
    }),
  heartbeat: (sessionId, elapsedMs) =>
    set((s) => {
      const cur = s.bySession[sessionId];
      if (!cur) return s;
      return { bySession: { ...s.bySession, [sessionId]: { ...cur, elapsedMs } } };
    }),
  clear: (sessionId) =>
    set((s) => {
      if (!(sessionId in s.bySession)) return s;
      const next = { ...s.bySession };
      delete next[sessionId];
      return { bySession: next };
    }),
}));
