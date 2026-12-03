//! M4 Plan → Act 执行流(§8.2)。
//!
//! 复用而非新建 Agent 内核:
//! - Plan 阶段产物是 DevPlan(只读调查得出),这里只做校验与拓扑排序执行
//! - Act 阶段按任务逐个建 ChangeSet(先记基线散列)→ 写前冲突检测 → 受控写入
//! - 任一任务失败/冲突 → 其依赖任务跳过,不继续无意义写入
//! - 回滚复用已有 backups,不另建快照体系
//!
//! 全部纯逻辑 + 注入式 VFS,不发 IPC,可在 node/jsdom 下测试。

import type { ChangeSet, ConflictReport, DevPlan, DevTask } from './types';
import { topoSortTasks, validatePlan } from './types';
import { applyChangeSet, defaultHasher, type FileContent, type Hasher, type Vfs } from './apply';
import { baselineOf } from './workbenchVfs';

export type TaskRunStatus = 'done' | 'failed' | 'skipped';

export interface TaskExecutionResult {
  taskId: string;
  title: string;
  status: TaskRunStatus;
  /** 实际写入/删除的文件(相对路径) */
  files: string[];
  /** 实际变更行数(写入内容行数之和;删除计 0) */
  lines: number;
  changeSetId: string | null;
  error?: string;
  conflicts?: ConflictReport[];
  /** 跳过的原因(依赖未完成等) */
  skippedReason?: string;
}

export interface ExecutePlanResult {
  /** 计划本身不合法(缺验收标准/依赖环等)时为 false,且不执行任何写入 */
  executable: boolean;
  problems: string[];
  results: TaskExecutionResult[];
  /** 本次执行创建的 ChangeSet(可用于按变更集回滚) */
  changeSets: ChangeSet[];
  /** 有任何任务失败 */
  hasFailure: boolean;
}

export interface ExecutePlanOptions {
  vfs: Vfs;
  /** 任务 id → 该任务要写入的文件内容;缺省视为不写文件(仅审计) */
  contentsByTask: Record<string, FileContent[]>;
  hash?: Hasher;
  /** 每个任务开始/结束回调(UI 进度用) */
  onTaskStart?: (task: DevTask) => void;
  onTaskDone?: (result: TaskExecutionResult) => void;
  now?: () => number;
}

/** 从任务文件列表建立 ChangeSet 基线(真实读取当前磁盘内容)。 */
export async function createChangeSet(
  planId: string,
  task: DevTask,
  vfs: Vfs,
  hash: Hasher = defaultHasher,
  now: () => number = Date.now,
): Promise<ChangeSet> {
  const files = [];
  for (const path of task.files) {
    files.push(await baselineOf(path, vfs, hash));
  }
  return {
    id: `cs-${planId}-${task.id}-${now()}`,
    plan_id: planId,
    created_at_ms: now(),
    files,
    status: 'open',
  };
}

function countLines(contents: FileContent[]): number {
  let n = 0;
  for (const c of contents) {
    if (c.content.length === 0) continue;
    n += c.content.split('\n').length;
  }
  return n;
}

/**
 * 执行一个已批准的 DevPlan。
 * 计划不合法时直接返回,不产生任何写入。
 */
export async function executePlan(
  plan: DevPlan,
  opts: ExecutePlanOptions,
): Promise<ExecutePlanResult> {
  const problems = validatePlan(plan);
  if (problems.length > 0) {
    return { executable: false, problems, results: [], changeSets: [], hasFailure: true };
  }

  const { order, cycle, dangling } = topoSortTasks(plan.tasks);
  if (cycle.length > 0 || dangling.length > 0) {
    return {
      executable: false,
      problems: [
        ...(cycle.length ? [`依赖环: ${cycle.join(' → ')}`] : []),
        ...(dangling.length ? [`悬空依赖: ${dangling.join(', ')}`] : []),
      ],
      results: [],
      changeSets: [],
      hasFailure: true,
    };
  }

  const hash = opts.hash ?? defaultHasher;
  const now = opts.now ?? Date.now;
  const planId = `plan-${now()}`;
  const byId = new Map(plan.tasks.map((t) => [t.id, t]));
  const resultById = new Map<string, TaskExecutionResult>();
  const results: TaskExecutionResult[] = [];
  const changeSets: ChangeSet[] = [];

  for (const task of order) {
    // 依赖未完成 → 跳过(不写任何文件)
    const blockedBy = task.depends_on.filter((d) => {
      const r = resultById.get(d);
      return !r || r.status !== 'done';
    });
    if (blockedBy.length > 0) {
      const r: TaskExecutionResult = {
        taskId: task.id,
        title: task.title,
        status: 'skipped',
        files: [],
        lines: 0,
        changeSetId: null,
        skippedReason: `依赖未完成: ${blockedBy.join(', ')}`,
      };
      resultById.set(task.id, r);
      results.push(r);
      opts.onTaskDone?.(r);
      continue;
    }

    opts.onTaskStart?.(task);

    const contents = opts.contentsByTask[task.id] ?? [];
    const changeset = await createChangeSet(planId, task, opts.vfs, hash, now);
    changeSets.push(changeset);

    const applied = await applyChangeSet(changeset, contents, opts.vfs, hash);
    let result: TaskExecutionResult;
    if (!applied.applied) {
      const conflicts = applied.conflicts;
      result = {
        taskId: task.id,
        title: task.title,
        status: 'failed',
        files: [],
        lines: 0,
        changeSetId: changeset.id,
        conflicts: conflicts.length ? conflicts : undefined,
        error:
          conflicts.length > 0
            ? `写前冲突,已暂停 ${conflicts.length} 个文件(未覆盖)`
            : applied.error ?? '写入失败',
      };
    } else {
      result = {
        taskId: task.id,
        title: task.title,
        status: 'done',
        files: task.files.slice(),
        lines: countLines(contents),
        changeSetId: changeset.id,
      };
    }
    resultById.set(task.id, result);
    results.push(result);
    opts.onTaskDone?.(result);
  }

  // 只为真实存在的任务产出结果(防御:order 里不应有未知 id)
  const filtered = results.filter((r) => byId.has(r.taskId));
  return {
    executable: true,
    problems: [],
    results: filtered,
    changeSets,
    hasFailure: filtered.some((r) => r.status === 'failed'),
  };
}

/** 汇总:已完成/失败/跳过计数(UI 摘要用)。 */
export function summarizeResults(results: TaskExecutionResult[]): {
  done: number;
  failed: number;
  skipped: number;
  total: number;
} {
  return {
    done: results.filter((r) => r.status === 'done').length,
    failed: results.filter((r) => r.status === 'failed').length,
    skipped: results.filter((r) => r.status === 'skipped').length,
    total: results.length,
  };
}
