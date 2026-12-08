//! R5 里程碑与截止时间 —— 用 ISO 日期(YYYY-MM-DD)做纯字符串比较。
//!
//! 不引入自动排期:截止时间由用户给定,状态只回答「过期 / 临近 / 正常」。
//! 日期用本地日历字符串,避免时区把 23:59 算成第二天。

export interface Milestone {
  id: string;
  title: string;
  /** YYYY-MM-DD;null = 未设截止时间 */
  due: string | null;
  done: boolean;
}

export type DueState = 'done' | 'overdue' | 'soon' | 'ok' | 'none';

let seq = 0;

export function newMilestone(title: string, due: string | null = null): Milestone {
  seq += 1;
  return {
    id: `m-${Date.now().toString(36)}-${seq}`,
    title: title.trim() || '未命名里程碑',
    due: normalizeDue(due),
    done: false,
  };
}

/** 只接受 YYYY-MM-DD;非法输入按未设置处理,不猜日期。 */
export function normalizeDue(due: string | null): string | null {
  if (!due) return null;
  const m = due.trim().match(/^(\d{4})-(\d{2})-(\d{2})$/);
  if (!m) return null;
  const d = new Date(Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3])));
  if (Number.isNaN(d.getTime())) return null;
  if (d.getUTCMonth() + 1 !== Number(m[2]) || d.getUTCDate() !== Number(m[3])) return null;
  return due.trim();
}

/** days = 截止日 - 今天(整数天);无法解析返回 null。 */
export function daysUntil(due: string | null, today: string): number | null {
  const d = normalizeDue(due);
  const t = normalizeDue(today);
  if (!d || !t) return null;
  const a = Date.parse(`${d}T00:00:00Z`);
  const b = Date.parse(`${t}T00:00:00Z`);
  return Math.round((a - b) / 86_400_000);
}

export function dueState(m: Milestone, today: string): DueState {
  if (m.done) return 'done';
  const days = daysUntil(m.due, today);
  if (days == null) return 'none';
  if (days < 0) return 'overdue';
  if (days <= 3) return 'soon';
  return 'ok';
}

export function dueLabel(m: Milestone, today: string): string {
  const state = dueState(m, today);
  if (state === 'none') return '未设截止';
  if (state === 'done') return '已完成';
  const days = daysUntil(m.due, today)!;
  if (days < 0) return `已逾期 ${-days} 天`;
  if (days === 0) return '今天截止';
  return `剩 ${days} 天`;
}
