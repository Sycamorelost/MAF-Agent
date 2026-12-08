import type { TodoItem } from '../../lib/ipc/session';

export const STATUS_LABELS: Record<string, string> = {
  pending: '待执行',
  in_progress: '执行中',
  completed: '已完成',
  cancelled: '已取消',
};

export const PRIORITY_LABELS: Record<string, string> = {
  high: '高优先级',
  medium: '中优先级',
  low: '低优先级',
};

export interface TodoProgress {
  total: number;
  done: number;
  percent: number;
  pending: number;
  cancelled: number;
}

/** 完成度只由真实 Todo 状态推导,不使用估算值。 */
export function todoProgress(todos: TodoItem[]): TodoProgress {
  const total = todos.length;
  const done = todos.filter((t) => t.status === 'completed').length;
  return {
    total,
    done,
    percent: total > 0 ? Math.round((done / total) * 100) : 0,
    pending: todos.filter((t) => t.status === 'pending').length,
    cancelled: todos.filter((t) => t.status === 'cancelled').length,
  };
}

export function currentStep(todos: TodoItem[]): TodoItem | undefined {
  return todos.find((t) => t.status === 'in_progress');
}

/** 紧凑栏摘要:当前步骤 > 全部完成 > 下一个待办 > 第一条。 */
export function summaryText(todos: TodoItem[], progress: TodoProgress, step?: TodoItem): string {
  if (step) return step.content;
  if (progress.total > 0 && progress.done === progress.total) return '全部任务已完成';
  return todos.find((t) => t.status === 'pending')?.content ?? todos[0]?.content ?? '';
}

export function elapsedLabel(from: number, now: number): string {
  const sec = Math.max(0, Math.floor((now - from) / 1000));
  return `${Math.floor(sec / 60)}:${String(sec % 60).padStart(2, '0')}`;
}
