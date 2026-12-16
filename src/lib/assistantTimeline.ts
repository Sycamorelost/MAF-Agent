//! assistant 输出时间线:正文、普通工具与子代理按内容顺序平级排列。
//! 实时子代理优先用结果中的 task_id 归位;结果未到前暂列末尾,不另起一套面板。

import type { SubagentTask } from '../stores/subagents';
import { parseTrace, splitTraceSegments, type Trace } from './toolTrace';

export type TimelineSegment =
  | { kind: 'text'; text: string }
  | { kind: 'traces'; raws: string[] }
  | { kind: 'subagent'; trace: Trace | null; task: SubagentTask | null };

const SUBAGENT_TOOLS = new Set(['delegate', 'spawn_agents']);

/** 子代理结果主体是 AgentTask JSON;即使正文被截断,开头的 task_id 通常仍可读取。 */
function taskIdsOf(trace: Trace): string[] {
  const collect = (re: RegExp) => {
    const ids: string[] = [];
    for (const match of trace.content.matchAll(re)) {
      if (!ids.includes(match[1])) ids.push(match[1]);
    }
    return ids;
  };
  const ids = collect(/"task_id"\s*:\s*"([^"\\]+)"/g);
  // 早期 AgentTask 只序列化 id;没有 task_id 时才回退,避免误取其他 JSON 字段。
  return ids.length > 0 ? ids : collect(/"id"\s*:\s*"([^"\\]+)"/g);
}

type Receipt = NonNullable<SubagentTask['receipt']>;

function stringList(value: unknown): string[] {
  return Array.isArray(value) ? value.filter((item): item is string => typeof item === 'string') : [];
}

/** 持久化结果是不可信 JSON:只提取卡片所需字段,缺省时回退原始结果卡片。 */
function receiptOf(value: unknown): Receipt | null {
  if (!value || typeof value !== 'object') return null;
  const row = value as Record<string, unknown>;
  if (typeof row.summary !== 'string') return null;
  const status = row.status === 'partial' || row.status === 'failed' ? row.status : 'completed';
  return {
    status,
    summary: row.summary,
    files: stringList(row.files),
    artifacts: stringList(row.artifacts),
    issues: stringList(row.issues),
    tests: typeof row.tests === 'string' ? row.tests : null,
  };
}

/** 从完整 AgentTask JSON 还原历史只读快照;截断或旧文本结果返回空数组。 */
function persistedTasksOf(trace: Trace): SubagentTask[] {
  const start = trace.content.indexOf('{');
  if (start < 0) return [];
  try {
    const root = JSON.parse(trace.content.slice(start)) as Record<string, unknown>;
    const values = Array.isArray(root.tasks)
      ? root.tasks
      : root.task && typeof root.task === 'object'
        ? [root.task]
        : [root];
    return values.flatMap((value, index) => {
      if (!value || typeof value !== 'object') return [];
      const row = value as Record<string, unknown>;
      const id = typeof row.task_id === 'string' ? row.task_id : row.id;
      if (typeof id !== 'string' || !id) return [];
      const knownRoles = ['explorer', 'worker', 'reviewer', 'planner', 'researcher', 'writer', 'devops'];
      const role = knownRoles.includes(String(row.role))
        ? (row.role as SubagentTask['role'])
        : 'explorer';
      const statuses = ['queued', 'running', 'waiting', 'completed', 'partial', 'failed', 'cancelled'];
      const status = statuses.includes(String(row.status))
        ? (row.status as SubagentTask['status'])
        : trace.ok
          ? 'completed'
          : 'failed';
      const action = typeof row.current_action === 'string' ? row.current_action : null;
      return [
        {
          task_id: id,
          parent_id: typeof row.parent_id === 'string' ? row.parent_id : null,
          role,
          title: typeof row.title === 'string' && row.title ? row.title : '子任务',
          status,
          depth: typeof row.depth === 'number' ? row.depth : 1,
          current_action: action,
          elapsed_ms: typeof row.elapsed_ms === 'number' ? row.elapsed_ms : (trace.elapsedMs ?? 0),
          receipt: receiptOf(row.receipt),
          firstSeen: index + 1,
          // 历史只保存最终动作,没有实时过程序列,不伪造 history。
          history: [],
        },
      ];
    });
  } catch {
    return [];
  }
}

/** 构造唯一时间线:delegate/spawn_agents 不进普通工具组,并打断其两侧分组。 */
export function buildAssistantTimeline(content: string, liveTasks: SubagentTask[] = []): TimelineSegment[] {
  const tasks = [...liveTasks].sort((a, b) => a.firstSeen - b.firstSeen);
  const byId = new Map(tasks.map((task) => [task.task_id, task]));
  const unplaced = new Set(tasks.map((task) => task.task_id));
  const out: TimelineSegment[] = [];

  const pushTrace = (raw: string) => {
    const last = out[out.length - 1];
    if (last?.kind === 'traces') last.raws.push(raw);
    else out.push({ kind: 'traces', raws: [raw] });
  };
  const pushTask = (task: SubagentTask, trace: Trace | null) => {
    out.push({ kind: 'subagent', trace, task });
    unplaced.delete(task.task_id);
  };

  for (const segment of splitTraceSegments(content)) {
    if (segment.kind === 'text') {
      out.push(segment);
      continue;
    }
    const trace = parseTrace(segment.raw);
    if (!trace || !SUBAGENT_TOOLS.has(trace.tool)) {
      pushTrace(segment.raw);
      continue;
    }

    const ids = taskIdsOf(trace);
    const persisted = persistedTasksOf(trace);
    let matched = ids
      .map((id) => byId.get(id))
      .filter((task): task is SubagentTask => !!task && unplaced.has(task.task_id));
    // 旧结果没有任务 ID:delegate 顺序与首次事件顺序一致;批量委派则吸收本批未归位任务。
    if (matched.length === 0 && persisted.length === 0 && ids.length === 0 && unplaced.size > 0) {
      const remaining = tasks.filter((task) => unplaced.has(task.task_id));
      matched = trace.tool === 'spawn_agents' ? remaining : remaining.slice(0, 1);
    }
    if (matched.length > 0) {
      matched.forEach((task, index) => pushTask(task, index === 0 ? trace : null));
    } else if (persisted.length > 0) {
      // 重启后没有实时 store,也能展示最终动作与结构化回执,而不是原始 JSON。
      persisted.forEach((task, index) => pushTask(task, index === 0 ? trace : null));
    } else {
      // 无法还原的旧记录保留原始结果,不错绑其他回复的任务。
      out.push({ kind: 'subagent', trace, task: null });
    }
  }

  // 事件先于工具结果到达:先在当前末尾显示运行状态,结果出现后由上面归位并去重。
  for (const task of tasks) {
    if (unplaced.has(task.task_id)) pushTask(task, null);
  }
  return out;
}

/** 超长消息预览:工具/子代理按固定权重计,正文在上限前最后一个换行处截断。 */
export function cutTimelineSegments(segments: TimelineSegment[], maxChars: number): TimelineSegment[] {
  const out: TimelineSegment[] = [];
  let used = 0;
  for (const segment of segments) {
    if (segment.kind !== 'text') {
      out.push(segment);
      used += 100;
      if (used >= maxChars) break;
      continue;
    }
    const remaining = maxChars - used;
    if (remaining <= 0) break;
    if (segment.text.length <= remaining) {
      out.push(segment);
      used += segment.text.length;
      continue;
    }
    const cut = segment.text.slice(0, remaining);
    const at = cut.lastIndexOf('\n');
    out.push({ ...segment, text: at > 0 ? cut.slice(0, at) : cut });
    break;
  }
  return out;
}
