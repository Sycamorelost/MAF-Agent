//! 终端输出合帧的冻结测试。
//! 关键不变量:低频单块零延迟、同窗口后续块合并、超长块立即写、dispose 不丢数据。

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { BATCH_IMMEDIATE_ABOVE, createFrameBatcher } from './frameBatcher';

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe('createFrameBatcher', () => {
  it('低频单块立即写(回显不加延迟)', () => {
    const out: string[] = [];
    const b = createFrameBatcher((d) => out.push(d), 16);
    b.push('a');
    expect(out).toEqual(['a']);
  });

  it('同窗口内的后续块合并为一次写入,顺序不变', () => {
    const out: string[] = [];
    const b = createFrameBatcher((d) => out.push(d), 16);
    b.push('a');
    b.push('b');
    b.push('c');
    expect(out).toEqual(['a']);
    vi.advanceTimersByTime(16);
    expect(out).toEqual(['a', 'bc']);
    expect(b.writeCount()).toBe(2);
  });

  it('窗口结束后恢复立即写,不会延迟累积', () => {
    const out: string[] = [];
    const b = createFrameBatcher((d) => out.push(d), 16);
    b.push('a');
    vi.advanceTimersByTime(16);
    b.push('b');
    expect(out).toEqual(['a', 'b']);
  });

  it('超长块立即写,不等窗口', () => {
    const out: string[] = [];
    const b = createFrameBatcher((d) => out.push(d), 16);
    b.push('x'.repeat(BATCH_IMMEDIATE_ABOVE));
    expect(out).toHaveLength(1);
  });

  it('flush 立即写出并清空缓冲', () => {
    const out: string[] = [];
    const b = createFrameBatcher((d) => out.push(d), 16);
    b.push('a');
    b.push('b');
    b.flush();
    expect(out).toEqual(['a', 'b']);
    vi.advanceTimersByTime(32);
    expect(out).toEqual(['a', 'b']);
  });

  it('dispose 会把缓冲内容写出后停止', () => {
    const out: string[] = [];
    const b = createFrameBatcher((d) => out.push(d), 16);
    b.push('head');
    b.push('tail');
    b.dispose();
    b.push('ignored');
    vi.advanceTimersByTime(32);
    expect(out).toEqual(['head', 'tail']);
  });

  it('空数据不产生写入', () => {
    const out: string[] = [];
    const b = createFrameBatcher((d) => out.push(d), 16);
    b.push('');
    vi.advanceTimersByTime(16);
    expect(out).toEqual([]);
  });
});
