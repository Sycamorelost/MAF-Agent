//! 任务中心模型:状态桶与时间排序的纯函数用例。

import { describe, expect, it } from 'vitest';
import type { BoardTask } from '../../lib/ipc';
import { bucketOf, compareUpdatedDesc, isOverdue, rankOf } from './taskModel';

function task(over: Partial<BoardTask>): BoardTask {
  return {
    id: 't',
    session_id: 's',
    session_title: '会话',
    project_name: null,
    title: '任务',
    goal: '',
    status: 'pending',
    phase: '',
    priority: 'normal',
    blocked: null,
    deadline: null,
    updated: '2026-12-07T10:00:00+08:00',
    steps_total: 0,
    steps_done: 0,
    ...over,
  };
}

describe('taskModel', () => {
  it('按真实时刻而非字符串比较更新顺序(不同时区)', () => {
    // 10:00+08:00 = 02:00Z,早于 03:00Z
    const a = task({ updated: '2026-12-07T10:00:00+08:00' });
    const b = task({ updated: '2026-12-07T03:00:00Z' });
    expect(compareUpdatedDesc(a, b)).toBeGreaterThan(0);
    expect(compareUpdatedDesc(b, a)).toBeLessThan(0);
  });

  it('无法解析时退化为字符串比较,不抛错', () => {
    const a = task({ updated: 'not-a-date' });
    const b = task({ updated: '2026-12-07 10:00:00' });
    expect(() => compareUpdatedDesc(a, b)).not.toThrow();
  });

  it('状态桶:终态 > 阻塞/逾期 > 进行中', () => {
    expect(bucketOf(task({ status: 'done' }))).toBe('done');
    expect(bucketOf(task({ status: 'running' }))).toBe('doing');
    expect(bucketOf(task({ status: 'paused', blocked: 'approval' }))).toBe('hold');
    expect(bucketOf(task({ status: 'pending', deadline: '2020-01-01T00:00:00Z' }))).toBe('hold');
    expect(isOverdue('2020-01-01T00:00:00Z')).toBe(true);
    expect(isOverdue(null)).toBe(false);
  });

  it('组内排序权重:阻塞最前,终态最后', () => {
    const hold = task({ status: 'paused', blocked: 'approval' });
    const running = task({ status: 'running' });
    const done = task({ status: 'done' });
    expect(rankOf(hold)).toBeLessThan(rankOf(running));
    expect(rankOf(running)).toBeLessThan(rankOf(done));
  });
});
