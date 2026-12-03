//! 运行时错误采集的冻结测试:
//! 有界(≤20)、同错误不刷屏、可清空、卸载后不再采集。

import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  clearRuntimeIssues,
  getRuntimeIssues,
  installRuntimeIssueCapture,
  MAX_ISSUES,
  recordRuntimeIssue,
  subscribeRuntimeIssues,
} from './runtimeIssues';

beforeEach(() => {
  clearRuntimeIssues();
});

describe('recordRuntimeIssue', () => {
  it('保留消息并按上限截断历史', () => {
    for (let i = 0; i < MAX_ISSUES + 5; i++) {
      recordRuntimeIssue({ kind: 'error', message: `err-${i}`, source: null, at: i });
    }
    const list = getRuntimeIssues();
    expect(list).toHaveLength(MAX_ISSUES);
    expect(list[list.length - 1].message).toBe(`err-${MAX_ISSUES + 4}`);
  });

  it('同一错误重复出现只保留一条', () => {
    recordRuntimeIssue({ kind: 'error', message: 'same', source: null });
    recordRuntimeIssue({ kind: 'error', message: 'same', source: null });
    expect(getRuntimeIssues()).toHaveLength(1);
  });

  it('空消息不记录', () => {
    recordRuntimeIssue({ kind: 'error', message: '   ', source: null });
    expect(getRuntimeIssues()).toHaveLength(0);
  });

  it('浏览器良性告警(ResizeObserver loop)不记录', () => {
    recordRuntimeIssue({
      kind: 'error',
      message: 'ResizeObserver loop completed with undelivered notifications.',
      source: null,
    });
    expect(getRuntimeIssues()).toHaveLength(0);
  });

  it('订阅者收到变更通知', () => {
    const fn = vi.fn();
    const off = subscribeRuntimeIssues(fn);
    recordRuntimeIssue({ kind: 'error', message: 'x', source: null });
    expect(fn).toHaveBeenCalledTimes(1);
    off();
    recordRuntimeIssue({ kind: 'error', message: 'y', source: null });
    expect(fn).toHaveBeenCalledTimes(1);
  });
});

describe('installRuntimeIssueCapture', () => {
  const makeTarget = () => {
    const listeners: Record<string, (e: Event) => void> = {};
    return {
      addEventListener: (t: string, l: (e: Event) => void) => {
        listeners[t] = l;
      },
      removeEventListener: (t: string) => {
        delete listeners[t];
      },
      fire: (t: string, e: Event) => listeners[t]?.(e),
      has: (t: string) => Boolean(listeners[t]),
    };
  };

  it('采集 error 与 unhandledrejection', () => {
    const target = makeTarget();
    installRuntimeIssueCapture(target);
    target.fire('error', { message: 'boom', filename: 'a.ts', lineno: 12 } as unknown as Event);
    target.fire('unhandledrejection', { reason: new Error('rejected') } as unknown as Event);
    const list = getRuntimeIssues();
    expect(list).toHaveLength(2);
    expect(list[0].source).toContain('a.ts:12');
    expect(list[1].message).toBe('rejected');
  });

  it('卸载后不再采集', () => {
    const target = makeTarget();
    const off = installRuntimeIssueCapture(target);
    off();
    expect(target.has('error')).toBe(false);
    expect(target.has('unhandledrejection')).toBe(false);
  });
});
