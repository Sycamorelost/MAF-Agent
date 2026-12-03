//! M4 把 DevPlan 接进现有 ChatRun(§8.2)—— 不新建 Agent 内核。
//!
//! 数据来源:助手正文里的 ` ```dev-plan ` JSON 代码块(Plan 阶段只读调查后的结构化产物)。
//! 生命周期:计划出现 → draft;用户批准 → 记基线(approved);ChatRun 结束 → 自动收尾归因。

import { useEffect, useRef } from 'react';
import { useMessagesStore } from '../../stores/messages';
import { useChatRunsStore } from '../../stores/chatRuns';
import { useDevPlanStore } from '../../stores/devPlan';
import { parseDesignContract } from '../../lib/devworkbench/designContract';
import type { DevPlan, DevTask } from '../../lib/devworkbench/types';

const PLAN_FENCE = /```dev-plan\s*([\s\S]*?)```/g;

function asString(v: unknown): string | null {
  return typeof v === 'string' ? v : null;
}

function parseTask(raw: unknown, i: number): DevTask | null {
  if (!raw || typeof raw !== 'object') return null;
  const o = raw as Record<string, unknown>;
  const title = asString(o.title);
  if (!title) return null;
  const arr = (v: unknown): string[] =>
    Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : [];
  return {
    id: asString(o.id) ?? `t${i + 1}`,
    title,
    files: arr(o.files),
    depends_on: arr(o.depends_on),
    command: asString(o.command) ?? undefined,
    acceptance: arr(o.acceptance),
    risk: asString(o.risk) ?? undefined,
    rollback: asString(o.rollback) ?? undefined,
    status: 'planned',
  };
}

/**
 * 从一段文本中解析 DevPlan(取最后一个合法块)。
 * 结构不完整时返回 null —— 宁可不出计划,也不出半截计划。
 */
export function parseDevPlan(text: string): DevPlan | null {
  if (!text) return null;
  const blocks = [...text.matchAll(PLAN_FENCE)];
  for (let i = blocks.length - 1; i >= 0; i--) {
    let obj: unknown;
    try {
      obj = JSON.parse(blocks[i][1]);
    } catch {
      continue;
    }
    if (!obj || typeof obj !== 'object') continue;
    const o = obj as Record<string, unknown>;
    const goal = asString(o.goal);
    if (!goal) continue;
    const rawTasks = Array.isArray(o.tasks) ? o.tasks : [];
    const tasks = rawTasks.map(parseTask).filter((t): t is DevTask => t !== null);
    if (tasks.length === 0) continue;
    const arr = (v: unknown): string[] =>
      Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : [];
    return {
      goal,
      constraints: arr(o.constraints),
      out_of_scope: arr(o.out_of_scope),
      tasks,
    };
  }
  return null;
}

/**
 * 判断最后一个 dev-plan 围栏是否已闭合。
 * 流式期间围栏没闭合就解析只会白跑,并且会让长计划被重复 JSON.parse。
 */
export function planFenceClosed(source: string): boolean {
  const open = source.lastIndexOf('```dev-plan');
  if (open < 0) return false;
  return source.indexOf('```', open + 3) >= 0;
}

/**
 * 会话级桥接:
 * - 监控正文/流式输出里的 dev-plan 块,首次出现时载入计划草稿(不覆盖已批准的计划)
 * - 监控 ChatRun 忙闲:一次运行结束后,若计划已批准则自动收尾归因
 */
export function useDevPlanBridge(sessionId: string): void {
  const streaming = useMessagesStore((s) => s.streaming[sessionId] ?? '');
  const messages = useMessagesStore((s) => s.bySession[sessionId]);
  const busy = useChatRunsStore((s) => {
    const r = s.bySession[sessionId];
    return !!r && (r.preparing || r.runId !== null);
  });

  const ingestedRef = useRef<string>('');
  const lastParseKeyRef = useRef<string>('');
  const sessionRef = useRef<string>('');
  const wasBusyRef = useRef(false);
  const contractSigRef = useRef<string>('');

  // 换会话:重置摄取去重,避免上一会话的同名计划挡住新计划
  if (sessionRef.current !== sessionId) {
    sessionRef.current = sessionId;
    ingestedRef.current = '';
    lastParseKeyRef.current = '';
    wasBusyRef.current = false;
    contractSigRef.current = '';
  }

  // 1) 计划摄取:流式与最近若干条历史消息都看,同一计划只载入一次
  useEffect(() => {
    const { plan, phase } = useDevPlanStore.getState();
    if (plan && phase !== 'draft') return; // 已批准/运行中不覆盖
    // 只看最近 5 条:计划通常出现在最近一轮回答里,避免每次全量拼接
    const tail = (messages ?? [])
      .slice(-5)
      .map((m) => (m as { content?: string }).content ?? '')
      .join('\n');
    const source = `${tail}\n${streaming}`;
    if (!source.includes('dev-plan')) return;
    // 流式期间每个 token 都会触发本 effect。只在围栏闭合后才尝试解析,
    // 并用解析位置做闸门,避免长计划被重复 JSON.parse 上千次。
    if (!planFenceClosed(source)) return;
    const open = source.lastIndexOf('```dev-plan');
    const closedAt = source.indexOf('```', open + 3);
    const parseKey = `${closedAt}:${source.length}`;
    if (parseKey === lastParseKeyRef.current) return;
    lastParseKeyRef.current = parseKey;

    const parsed = parseDevPlan(source);
    if (!parsed) return;
    const sig = `${parsed.goal}::${parsed.tasks.map((t) => t.id).join(',')}`;
    if (sig === ingestedRef.current) return;
    ingestedRef.current = sig;
    void useDevPlanStore.getState().setPlan(sessionId, parsed, null);
  }, [messages, streaming, sessionId]);

  // 2) 设计契约摄取:页面任务产出的 ```design-contract 块(与计划相互独立)
  useEffect(() => {
    const tail = (messages ?? [])
      .slice(-5)
      .map((m) => (m as { content?: string }).content ?? '')
      .join('\n');
    const source = `${tail}\n${streaming}`;
    if (!source.includes('design-contract')) return;
    const contract = parseDesignContract(source);
    if (!contract) return;
    const sig = `${contract.goal}::${contract.acceptance.join('|')}`;
    if (sig === contractSigRef.current) return;
    contractSigRef.current = sig;
    useDevPlanStore.getState().setDesignContract(contract);
  }, [messages, streaming]);

  // 3) 运行期:忙 → 计划已批准则标记运行中;忙 → 闲 且已批准/运行中则自动归因
  useEffect(() => {
    const { plan, phase, finalize, markRunning } = useDevPlanStore.getState();
    if (busy) {
      if (plan && phase === 'approved') markRunning();
    } else if (wasBusyRef.current) {
      if (plan && (phase === 'approved' || phase === 'running')) void finalize();
    }
    wasBusyRef.current = busy;
  }, [busy]);
}
