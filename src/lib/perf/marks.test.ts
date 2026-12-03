import { describe, expect, it, vi } from 'vitest';
import {
  PERF_BUDGETS,
  PerfTracker,
  evaluateAllBudgets,
  evaluateBudget,
  observeLongTasks,
  percentile,
} from './marks';

describe('percentile', () => {
  it('空数组返回 0', () => {
    expect(percentile([], 95)).toBe(0);
  });

  it('单值返回自身', () => {
    expect(percentile([42], 95)).toBe(42);
  });

  it('p50 取中位数', () => {
    expect(percentile([10, 20, 30], 50)).toBe(20);
  });

  it('p95 接近最大值', () => {
    const values = Array.from({ length: 100 }, (_, i) => i + 1);
    expect(percentile(values, 95)).toBeCloseTo(95.05, 1);
  });

  it('插值计算正确', () => {
    expect(percentile([0, 100], 50)).toBe(50);
  });
});

describe('PerfTracker', () => {
  it('记录并读取采样', () => {
    const t = new PerfTracker();
    t.record('a', 10);
    t.record('a', 20);
    expect(t.samples('a').map((s) => s.durationMs)).toEqual([10, 20]);
  });

  it('环形缓冲不超过上限', () => {
    const t = new PerfTracker(3);
    [1, 2, 3, 4, 5].forEach((v) => t.record('a', v));
    expect(t.samples('a')).toHaveLength(3);
    expect(t.samples('a').map((s) => s.durationMs)).toEqual([3, 4, 5]);
  });

  it('measure 记录耗时并返回结果', async () => {
    const t = new PerfTracker();
    const out = await t.measure('op', () => {
      const start = performance.now();
      while (performance.now() - start < 2) { /* 忙等 2ms */ }
      return 'ok';
    });
    expect(out).toBe('ok');
    expect(t.samples('op')).toHaveLength(1);
    expect(t.samples('op')[0].durationMs).toBeGreaterThan(0);
  });

  it('measure 异常时仍记录耗时', async () => {
    const t = new PerfTracker();
    await expect(t.measure('bad', () => { throw new Error('x'); })).rejects.toThrow('x');
    expect(t.samples('bad')).toHaveLength(1);
  });

  it('clear 清空所有指标', () => {
    const t = new PerfTracker();
    t.record('a', 1);
    t.clear();
    expect(t.names()).toEqual([]);
  });
});

describe('预算评估', () => {
  it('无采样时判定不通过(不得默认通过)', () => {
    const t = new PerfTracker();
    const r = evaluateBudget(t, PERF_BUDGETS[0]);
    expect(r.pass).toBe(false);
    expect(r.samples).toBe(0);
  });

  it('p95 在预算内通过', () => {
    const t = new PerfTracker();
    Array.from({ length: 100 }, () => t.record('preview.feedback', 50));
    const r = evaluateBudget(t, PERF_BUDGETS[0]);
    expect(r.pass).toBe(true);
    expect(r.p95).toBe(50);
  });

  it('p95 超预算不通过', () => {
    const t = new PerfTracker();
    Array.from({ length: 100 }, () => t.record('preview.feedback', 400));
    const r = evaluateBudget(t, PERF_BUDGETS[0]);
    expect(r.pass).toBe(false);
  });

  it('evaluateAllBudgets 覆盖全部预算项', () => {
    const t = new PerfTracker();
    const all = evaluateAllBudgets(t);
    expect(all).toHaveLength(PERF_BUDGETS.length);
    expect(all.every((r) => r.pass === false)).toBe(true);
  });
});

describe('observeLongTasks', () => {
  it('环境不支持时返回 no-op 且不抛错', () => {
    const original = globalThis.PerformanceObserver;
    // @ts-expect-error 测试环境移除
    delete globalThis.PerformanceObserver;
    const stop = observeLongTasks(() => {});
    expect(typeof stop).toBe('function');
    expect(() => stop()).not.toThrow();
    if (original) globalThis.PerformanceObserver = original;
  });

  it('支持时订阅并能在取消后 disconnect', () => {
    const disconnect = vi.fn();
    const observe = vi.fn();
    const original = globalThis.PerformanceObserver;
    // @ts-expect-error 注入 mock
    globalThis.PerformanceObserver = class {
      constructor(_cb: unknown) { void _cb; }
      observe = observe;
      disconnect = disconnect;
    };
    const stop = observeLongTasks(() => {});
    expect(observe).toHaveBeenCalled();
    stop();
    expect(disconnect).toHaveBeenCalled();
    globalThis.PerformanceObserver = original;
  });
});
