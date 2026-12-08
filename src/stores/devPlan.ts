//! M4 Plan/Act 会话状态(§8.2)—— 把 DevPlan 接到现有 ChatRun 执行流。
//!
//! 关键取舍:不新建 Agent 内核。Agent 仍用既有 fs 工具写入;本 store 负责:
//! 1. 批准计划时对计划目标文件做一次基线快照(ChangeSet),供写后归因与回滚
//! 2. 运行结束后比对散列,得出"实际改动的文件/行数/变更 ID",替换自由文本"已完成"
//! 3. 回滚复用 backups,不做第二套快照

import { create } from 'zustand';
import type { ChangeSet, DevPlan, DevTask } from '../lib/devworkbench/types';
import type { DesignContract } from '../lib/devworkbench/designContract';
import { buildPlanContract, type PlanContract } from '../lib/devworkbench/planContract';
import { normalizePath, validatePlan } from '../lib/devworkbench/types';
import { baselineOf, hashFileContent, workbenchVfs } from '../lib/devworkbench/workbenchVfs';
import { rollbackChangeSet, type RollbackResult } from '../lib/devworkbench/rollback';
import { taskSetPlan, type TaskStep } from '../lib/ipc/task';

export type PlanPhase = 'draft' | 'approved' | 'running' | 'done' | 'failed';

export interface FileDelta {
  path: string;
  /** 基线散列(批准时) */
  before: string;
  /** 运行后散列 */
  after: string;
  /** 运行后不存在 */
  deleted: boolean;
}

interface DevPlanState {
  sessionId: string | null;
  plan: DevPlan | null;
  /** 关联的任务卡片 id(计划写回 tasks 用) */
  taskId: string | null;
  phase: PlanPhase;
  problems: string[];
  changeSet: ChangeSet | null;
  deltas: FileDelta[];
  lastRollback: RollbackResult | null;
  error: string | null;
  /** 页面任务的设计契约(与计划独立的产物,可单独出现) */
  designContract: DesignContract | null;
  /** C1 计划契约:验收标准 → 可执行检查(批准后并入验证步骤) */
  contract: PlanContract | null;

  setPlan: (sessionId: string, plan: DevPlan, taskId?: string | null) => Promise<void>;  clear: () => void;
  /** 写入/清空设计契约 */
  setDesignContract: (contract: DesignContract | null) => void;
  /** 批准:校验计划 + 基线快照 + 步骤写回 task */
  approve: () => Promise<boolean>;
  /** 标记运行中(外部 ChatRun 开始) */
  markRunning: () => void;
  /** 收尾:比对散列,产出实际改动集 */
  finalize: () => Promise<void>;
  /** 按变更集回滚 */
  rollback: () => Promise<void>;
}

/** DevPlan 任务 → 可写入 task.plan 的步骤。 */
export function planToSteps(plan: DevPlan): TaskStep[] {
  return plan.tasks.map((t) => ({
    id: t.id,
    title: t.title,
    status: t.status === 'done' ? 'completed' : t.status === 'running' ? 'in_progress' : 'pending',
  }));
}

function plannedPathsOf(plan: DevPlan): string[] {
  const set = new Set<string>();
  for (const t of plan.tasks) for (const f of t.files) set.add(f);
  return [...set];
}

const EMPTY_PLAN_STATE = {
  sessionId: null,
  plan: null,
  taskId: null,
  phase: 'draft' as PlanPhase,
  problems: [] as string[],
  changeSet: null,
  deltas: [] as FileDelta[],
  lastRollback: null,
  error: null,
  designContract: null,
  contract: null,
};

export const useDevPlanStore = create<DevPlanState>((set, get) => ({
  ...EMPTY_PLAN_STATE,

  setPlan: (sessionId, plan, taskId = null) => {
    set({
      ...EMPTY_PLAN_STATE,
      sessionId,
      plan,
      taskId,
      problems: validatePlan(plan),
      contract: buildPlanContract(plan),
    });
    return Promise.resolve();
  },

  clear: () => set({ ...EMPTY_PLAN_STATE }),

  setDesignContract: (contract) => set({ designContract: contract }),

  approve: async () => {
    const { plan, taskId, sessionId } = get();
    if (!plan) return false;
    const problems = validatePlan(plan);
    if (problems.length > 0) {
      set({ problems, error: '计划未通过校验,不能批准' });
      return false;
    }
    const vfs = workbenchVfs(sessionId);
    const files = [];
    for (const path of plannedPathsOf(plan)) {
      files.push(await baselineOf(path, vfs));
    }
    const changeSet: ChangeSet = {
      id: `cs-${Date.now()}`,
      plan_id: `plan-${Date.now()}`,
      created_at_ms: Date.now(),
      files,
      status: 'open',
    };
    if (taskId) {
      await taskSetPlan(taskId, planToSteps(plan)).catch(() => undefined);
    }
    set({
      changeSet,
      phase: 'approved',
      problems: [],
      error: null,
      deltas: [],
      // 批准时重算一次:批准前可能做过手动修正(未来可编辑),别用旧契约
      contract: buildPlanContract(plan),
    });
    return true;
  },

  markRunning: () => set({ phase: 'running' }),

  finalize: async () => {
    const { plan, changeSet, sessionId } = get();
    if (!plan || !changeSet) return;
    const vfs = workbenchVfs(sessionId);
    const deltas: FileDelta[] = [];
    for (const f of changeSet.files) {
      const content = await vfs.get(f.path);
      const after = content == null ? '' : await hashFileContent(content);
      if (after !== f.hash) {
        deltas.push({ path: f.path, before: f.hash, after, deleted: content == null });
      }
    }
    set({ deltas, phase: 'done' });
  },

  rollback: async () => {
    const { changeSet, sessionId } = get();
    if (!changeSet) return;
    const res = await rollbackChangeSet(changeSet, sessionId);
    set({
      lastRollback: res,
      phase: res.failed.length === 0 ? 'draft' : 'failed',
      deltas: [],
    });
  },
}));

/** 便于任务卡片展示:计划里某文件被哪些任务覆盖。 */
export function tasksForPath(plan: DevPlan | null, path: string): DevTask[] {
  if (!plan) return [];
  const target = normalizePath(path);
  return plan.tasks.filter((t) => t.files.some((f) => normalizePath(f) === target));
}
