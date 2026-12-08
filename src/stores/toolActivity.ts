/* eslint-disable no-control-regex -- 仅匹配并剥离不可信终端输出中的控制字符 */
import { create } from 'zustand';

export type CommandStatus =
  | 'preparing'
  | 'running'
  | 'success'
  | 'failed'
  | 'cancelled'
  | 'background';

/** 单个工具调用的有界实时活动；终态保留到本轮结束，由工具轨迹接管长期展示。 */
export interface ToolActivity {
  toolCallId: string;
  tool: string;
  server: string;
  args: string | null;
  startedAt: number;
  elapsedMs: number | null;
  lastLine: string | null;
  status: CommandStatus;
  logs: string[];
  logBytes: number;
  endedAt: number | null;
}

type ActivityStart = Pick<ToolActivity, 'toolCallId' | 'tool' | 'server' | 'args'>;
type ActivityMap = Record<string, ToolActivity>;

interface ToolActivityState {
  /** 兼容旧调用：指向会话内最近启动且仍在运行的活动。 */
  bySession: Record<string, ToolActivity | undefined>;
  /** 新事实源：按 sessionId + toolCallId 隔离并行命令。 */
  activities: Record<string, ActivityMap | undefined>;
  start: (sessionId: string, a: ActivityStart) => void;
  progress: (sessionId: string, toolCallId: string, chunk: string) => void;
  heartbeat: (sessionId: string, elapsedMs: number) => void;
  finish: (
    sessionId: string,
    toolCallId: string,
    result: { ok: boolean; elapsedMs: number | null; content?: string },
  ) => void;
  cancel: (sessionId: string) => void;
  clear: (sessionId: string) => void;
}

const MAX_LINE = 300;
const MAX_LOG_LINE = 2000;
const MAX_LOG_LINES = 200;
const MAX_LOG_BYTES = 64 * 1024;
const encoder = new TextEncoder();

function cleanLine(line: string): string {
  return line
    .replace(/\u001b\[[0-?]*[ -/]*[@-~]/g, '')
    .replace(/\u001b\][^\u0007]*(?:\u0007|\u001b\\)/g, '')
    .replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/g, '')
    .slice(0, MAX_LOG_LINE);
}

function lineBytes(line: string): number {
  return encoder.encode(line).byteLength + 1;
}

function withOutput(a: ToolActivity, chunk: string): ToolActivity {
  const incoming = chunk
    .split(/\r?\n/)
    .map(cleanLine)
    .filter((line) => line.trim().length > 0);
  if (incoming.length === 0) return a;
  const logs = [...a.logs, ...incoming];
  let logBytes = a.logBytes + incoming.reduce((sum, line) => sum + lineBytes(line), 0);
  while (logs.length > MAX_LOG_LINES || logBytes > MAX_LOG_BYTES) {
    logBytes -= lineBytes(logs[0]);
    logs.shift();
  }
  const last = incoming[incoming.length - 1].trim().replace(/\s+/g, ' ');
  return {
    ...a,
    logs,
    logBytes,
    lastLine: last.length > MAX_LINE ? last.slice(0, MAX_LINE) : last,
  };
}

function latestRunning(map: ActivityMap | undefined): ToolActivity | undefined {
  const running = Object.values(map ?? {}).filter(
    (a) => a.status === 'running' || a.status === 'preparing',
  );
  return running[running.length - 1];
}

export const useToolActivityStore = create<ToolActivityState>((set) => ({
  bySession: {},
  activities: {},
  start: (sessionId, input) =>
    set((s) => {
      const activity: ToolActivity = {
        ...input,
        startedAt: Date.now(),
        elapsedMs: null,
        lastLine: null,
        status: 'running',
        logs: [],
        logBytes: 0,
        endedAt: null,
      };
      const session = { ...s.activities[sessionId], [activity.toolCallId]: activity };
      return {
        activities: { ...s.activities, [sessionId]: session },
        bySession: { ...s.bySession, [sessionId]: activity },
      };
    }),
  progress: (sessionId, toolCallId, chunk) =>
    set((s) => {
      const session = s.activities[sessionId];
      const current = session?.[toolCallId];
      if (!session || !current || (current.status !== 'running' && current.status !== 'preparing')) {
        return s;
      }
      const updated = withOutput(current, chunk);
      if (updated === current) return s;
      const nextSession = { ...session, [toolCallId]: updated };
      const visible = s.bySession[sessionId];
      return {
        activities: { ...s.activities, [sessionId]: nextSession },
        bySession:
          visible?.toolCallId === toolCallId
            ? { ...s.bySession, [sessionId]: updated }
            : s.bySession,
      };
    }),
  heartbeat: (sessionId, elapsedMs) =>
    set((s) => {
      const session = s.activities[sessionId];
      if (!session) return s;
      const nextSession = Object.fromEntries(
        Object.entries(session).map(([id, a]) => [
          id,
          a.status === 'running' || a.status === 'preparing' ? { ...a, elapsedMs } : a,
        ]),
      );
      return {
        activities: { ...s.activities, [sessionId]: nextSession },
        bySession: { ...s.bySession, [sessionId]: latestRunning(nextSession) },
      };
    }),
  finish: (sessionId, toolCallId, result) =>
    set((s) => {
      const session = s.activities[sessionId];
      const current = session?.[toolCallId];
      if (!session || !current || current.endedAt !== null) return s;
      let updated: ToolActivity = {
        ...current,
        status: result.ok ? 'success' : 'failed',
        elapsedMs: result.elapsedMs ?? current.elapsedMs,
        endedAt: Date.now(),
      };
      if (updated.logs.length === 0 && result.content) updated = withOutput(updated, result.content);
      const nextSession = { ...session, [toolCallId]: updated };
      return {
        activities: { ...s.activities, [sessionId]: nextSession },
        bySession: { ...s.bySession, [sessionId]: latestRunning(nextSession) },
      };
    }),
  cancel: (sessionId) =>
    set((s) => {
      const session = s.activities[sessionId];
      if (!session) return s;
      const now = Date.now();
      const nextSession = Object.fromEntries(
        Object.entries(session).map(([id, a]) => [
          id,
          a.endedAt === null
            ? { ...a, status: 'cancelled' as const, endedAt: now, elapsedMs: now - a.startedAt }
            : a,
        ]),
      );
      return {
        activities: { ...s.activities, [sessionId]: nextSession },
        bySession: { ...s.bySession, [sessionId]: undefined },
      };
    }),
  clear: (sessionId) =>
    set((s) => {
      if (!(sessionId in s.bySession) && !(sessionId in s.activities)) return s;
      const bySession = { ...s.bySession };
      const activities = { ...s.activities };
      delete bySession[sessionId];
      delete activities[sessionId];
      return { bySession, activities };
    }),
}));
