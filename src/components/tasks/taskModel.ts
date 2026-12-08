//! 任务中心共享模型:筛选档、状态桶、排序权重与展示文案。
//! 页面与卡片组件共用,避免两处各写一份状态判断。

import type { BoardTask } from '../../lib/ipc';

export const PHASE_LABEL: Record<string, string> = {
  planning: '规划',
  executing: '执行',
  verifying: '验证',
};

export const BLOCK_LABEL: Record<string, string> = {
  approval: '待审批',
  decision: '待决策',
  error: '出错待处理',
};

export const STATUS_LABEL: Record<string, string> = {
  pending: '待开始',
  running: '进行中',
  paused: '已暂停',
  done: '已完成',
  failed: '已失败',
  cancelled: '已取消',
};

/** 页面筛选档:与卡片状态桶一一对应。 */
export type TaskFilter = 'all' | 'doing' | 'hold' | 'done';
export type TaskBucket = Exclude<TaskFilter, 'all'>;

export const FILTERS: { key: TaskFilter; label: string }[] = [
  { key: 'all', label: '全部' },
  { key: 'doing', label: '进行中' },
  { key: 'hold', label: '待处理' },
  { key: 'done', label: '已完成' },
];

export function isOverdue(deadline: string | null): boolean {
  if (!deadline) return false;
  const t = new Date(deadline).getTime();
  return Number.isFinite(t) && t < Date.now();
}

export function deadlineLabel(deadline: string | null): string {
  if (!deadline) return '';
  const d = new Date(deadline);
  if (Number.isNaN(d.getTime())) return '';
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getMonth() + 1}/${d.getDate()} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** 状态桶:终态优先,其次阻塞/逾期。 */
export function bucketOf(t: BoardTask): TaskBucket {
  if (t.status === 'done' || t.status === 'failed') return 'done';
  if (t.blocked || isOverdue(t.deadline)) return 'hold';
  return 'doing';
}

/** 组内排序权重:阻塞/逾期 > 运行中 > 待开始 > 暂停 > 终态。 */
export function rankOf(t: BoardTask): number {
  if (t.blocked || isOverdue(t.deadline)) return 0;
  switch (t.status) {
    case 'running':
      return 1;
    case 'pending':
      return 2;
    case 'paused':
      return 3;
    default:
      return 4;
  }
}

/** 最近更新降序:优先按时间解析(兼容 RFC3339 与 `YYYY-MM-DD HH:mm:ss`),失败再退化字符串比较。 */
export function compareUpdatedDesc(a: BoardTask, b: BoardTask): number {
  const ta = Date.parse(a.updated);
  const tb = Date.parse(b.updated);
  if (Number.isFinite(ta) && Number.isFinite(tb)) return tb - ta;
  return b.updated.localeCompare(a.updated);
}
