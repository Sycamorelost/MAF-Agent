//! 会话需求决策 IPC(与后端 `decision` 模块字段一致,使用 snake_case)。

import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface DecisionOption {
  id: string;
  title: string;
  description?: string | null;
}

/** single | multiple | open */
export type DecisionSelectionMode = 'single' | 'multiple' | 'open';

export interface DecisionQuestion {
  id: string;
  prompt: string;
  context?: string | null;
  required: boolean;
  selection_mode: DecisionSelectionMode;
  allow_custom: boolean;
  options: DecisionOption[];
  recommended: string[];
  recommended_reason?: string | null;
}

export interface DecisionRequest {
  decision_id: string;
  session_id: string;
  /** 决策所属分支:卡片与摘要随分支隔离(旧记录缺省为主分支)。 */
  branch_id?: string;
  run_id: string;
  tool_call_id: string;
  topic: string;
  stage: string;
  source: string;
  questions: DecisionQuestion[];
  created: string;
}

export interface DecisionAnswer {
  question_id: string;
  selected: string[];
  custom: string;
}

export interface DecisionRecord extends Omit<DecisionRequest, 'created'> {
  answers: DecisionAnswer[];
  note: string;
  status: string;
  resolution: string;
  summary: string;
  created: string;
  resolved: string | null;
}

export interface DecisionSubmitResult {
  live: boolean;
  status: string;
  summary: string;
  resume_text: string | null;
}

export interface DecisionPolicyView {
  global: string;
  session: string | null;
}

/** 待处理决策:实时通道 + 重启后仍 pending 的持久化记录;按分支过滤。 */
export const decisionPending = (sessionId: string, branchId?: string) =>
  invoke<DecisionRequest[]>('decision_pending', { sessionId, branchId: branchId ?? null });

/** 最近已解决/取消的决策(会话底部摘要);按分支过滤。 */
export const decisionRecent = (sessionId: string, limit = 3, branchId?: string) =>
  invoke<DecisionRecord[]>('decision_recent', { sessionId, limit, branchId: branchId ?? null });

/** sessionId 用于后端校验归属:决策只能由所属会话提交。 */
export const decisionSubmit = (
  decisionId: string,
  answers: DecisionAnswer[],
  note: string,
  sessionId?: string,
) =>
  invoke<DecisionSubmitResult>('decision_submit', {
    decisionId,
    answers,
    note,
    sessionId: sessionId ?? null,
  });

/** scope: task = 仅本次任务;session = 本会话后续同类问题不再询问。 */
export const decisionAuto = (sessionId: string, decisionId: string | null, scope: 'task' | 'session') =>
  invoke<DecisionSubmitResult>('decision_auto', { sessionId, decisionId, scope });

/** sessionId 用于后端校验归属:不能从别的会话取消本会话的等待。 */
export const decisionCancel = (decisionId: string, sessionId?: string) =>
  invoke<void>('decision_cancel', { decisionId, sessionId: sessionId ?? null });

export const decisionGetPolicy = (sessionId?: string) =>
  invoke<DecisionPolicyView>('decision_get_policy', { sessionId: sessionId ?? null });

/** 不传 sessionId = 保存全局默认;会话传 smart = 恢复询问。 */
export const decisionSetPolicy = (mode: 'smart' | 'auto', sessionId?: string) =>
  invoke<void>('decision_set_policy', { sessionId: sessionId ?? null, mode });

/** 会话决策事件名;payload 为 `{ kind, request, record }`。 */
export const decisionEvent = (sessionId: string) => `session-decision-${sessionId}`;

export interface DecisionEventPayload {
  kind: 'pending' | 'resolved';
  request: DecisionRequest | null;
  record: DecisionRecord | null;
}

export function onDecisionEvent(
  sessionId: string,
  cb: (payload: DecisionEventPayload) => void,
): Promise<UnlistenFn> {
  return listen<DecisionEventPayload>(decisionEvent(sessionId), (e) => cb(e.payload));
}
