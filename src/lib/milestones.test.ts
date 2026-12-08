//! R5 里程碑日期的冻结测试。

import { describe, expect, it } from 'vitest';
import { daysUntil, dueLabel, dueState, newMilestone, normalizeDue } from './milestones';

describe('milestones', () => {
  it('只接受合法 YYYY-MM-DD', () => {
    expect(normalizeDue('2026-02-29')).toBeNull();
    expect(normalizeDue('2026-12-31')).toBe('2026-12-31');
    expect(normalizeDue('12/31')).toBeNull();
  });

  it('天数差按 UTC 日历计算', () => {
    expect(daysUntil('2026-01-02', '2026-01-01')).toBe(1);
    expect(daysUntil('2025-12-31', '2026-01-01')).toBe(-1);
  });

  it('状态区分逾期/临近/正常/完成', () => {
    const today = '2026-01-10';
    expect(dueState(newMilestone('a', '2026-01-09'), today)).toBe('overdue');
    expect(dueState(newMilestone('b', '2026-01-12'), today)).toBe('soon');
    expect(dueState(newMilestone('c', '2026-02-01'), today)).toBe('ok');
    expect(dueState({ ...newMilestone('d', '2026-01-01'), done: true }, today)).toBe('done');
    expect(dueState(newMilestone('e'), today)).toBe('none');
  });

  it('标签可读', () => {
    expect(dueLabel(newMilestone('a', '2026-01-09'), '2026-01-10')).toBe('已逾期 1 天');
    expect(dueLabel(newMilestone('b', '2026-01-10'), '2026-01-10')).toBe('今天截止');
  });
});
