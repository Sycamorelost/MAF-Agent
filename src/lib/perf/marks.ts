//! M6 性能观测与预算 —— §9.2 指标的可测实现。
//!
//! 只做:采样、统计(p50/p95)、长任务观测、预算判定。
//! 不做:自动优化、屏蔽慢用例。

export interface PerfSample {
  name: string;
  durationMs: number;
  at: number;
}

/** 有界环形缓冲采样器(默认保留最近 200 条/指标)。 */
export class PerfTracker {
  private readonly map = new Map<string, PerfSample[]>();
  private readonly cap: number;

  constructor(cap = 200) {
    this.cap = cap;
  }

  record(name: string, durationMs: number, at = Date.now()): void {
    const list = this.map.get(name) ?? [];
    list.push({ name, durationMs, at });
    if (list.length > this.cap) list.splice(0, list.length - this.cap);
    this.map.set(name, list);
  }

  /** 计时一个同步/异步操作。 */
  async measure<T>(name: string, fn: () => Promise<T> | T): Promise<T> {
    const start = performance.now();
    try {
      return await fn();
    } finally {
      this.record(name, performance.now() - start);
    }
  }

  samples(name: string): PerfSample[] {
    return [...(this.map.get(name) ?? [])];
  }

  names(): string[] {
    return [...this.map.keys()];
  }

  clear(): void {
    this.map.clear();
  }
}

/** 线性插值分位数(与常见实现一致,便于与实测比较)。 */
export function percentile(values: number[], p: number): number {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  if (sorted.length === 1) return sorted[0];
  const rank = (p / 100) * (sorted.length - 1);
  const lo = Math.floor(rank);
  const hi = Math.ceil(rank);
  if (lo === hi) return sorted[lo];
  return sorted[lo] + (sorted[hi] - sorted[lo]) * (rank - lo);
}

// ============ 预算(§9.2) ============

export interface Budget {
  key: string;
  label: string;
  /** 门槛(ms),p95 判定 */
  p95Ms: number;
}

export const PERF_BUDGETS: readonly Budget[] = [
  { key: 'preview.feedback', label: '预览操作反馈', p95Ms: 100 },
  { key: 'preview.cached', label: '已缓存文本/图片首预览', p95Ms: 300 },
  { key: 'terminal.echo', label: '终端输入回显', p95Ms: 50 },
  { key: 'panel.toggle', label: '面板收起/展开', p95Ms: 100 },
];

/** 仅观测、§9.2 未设固定门槛的指标:仍需在性能面板可见,但不参与预算通过判定。 */
export const OBSERVED_METRICS: readonly { key: string; label: string }[] = [
  { key: 'preview.load', label: '未缓存首预览(含 Office 解析)' },
  { key: 'chat.first_token', label: 'chat 首 token 延迟' },
  { key: 'task.first_token', label: 'task 首 token 延迟' },
  { key: 'chat.token_total', label: 'chat 请求 token 总量' },
  { key: 'task.token_total', label: 'task 请求 token 总量' },
];

export interface BudgetResult {
  key: string;
  label: string;
  p95: number;
  budget: number;
  pass: boolean;
  samples: number;
}

/** 按预算评估某个指标的当前采样。 */
export function evaluateBudget(
  tracker: PerfTracker,
  budget: Budget,
): BudgetResult {
  const values = tracker.samples(budget.key).map((s) => s.durationMs);
  const p95 = percentile(values, 95);
  return {
    key: budget.key,
    label: budget.label,
    p95: Math.round(p95 * 10) / 10,
    budget: budget.p95Ms,
    pass: values.length === 0 ? false : p95 <= budget.p95Ms,
    samples: values.length,
  };
}

export function evaluateAllBudgets(tracker: PerfTracker): BudgetResult[] {
  return PERF_BUDGETS.map((b) => evaluateBudget(tracker, b));
}

// ============ 长任务观测 ============

export interface LongTaskInfo {
  durationMs: number;
  startTime: number;
}

/**
 * 订阅长任务(>50ms 的主线程阻塞)。
 * 环境不支持时返回 no-op 取消函数,不抛错。
 */
export function observeLongTasks(
  onTask: (info: LongTaskInfo) => void,
): () => void {
  if (typeof PerformanceObserver === 'undefined') return () => {};
  try {
    const obs = new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) {
        onTask({ durationMs: entry.duration, startTime: entry.startTime });
      }
    });
    obs.observe({ type: 'longtask', buffered: true });
    return () => obs.disconnect();
  } catch {
    return () => {};
  }
}

/** 全局单例(UI 计时埋点共用)。 */
export const perfTracker = new PerfTracker();
