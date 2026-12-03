//! M6 性能预算面板 —— 把 §9.2 预算判定与长任务观测结果可视化呈现。
//!
//! 只读展示:不自动优化,只把"哪条预算超了、超了多少、最近有哪些长任务"暴露给人/模型,
//! 作为优化动作的输入。预算判定沿用 evaluateAllBudgets 的不变量:0 样本 = 不通过。

import { useEffect, useMemo, useState } from 'react';
import {
  evaluateAllBudgets,
  OBSERVED_METRICS,
  observeLongTasks,
  percentile,
  perfTracker,
  type BudgetResult,
  type LongTaskInfo,
} from '../../lib/perf/marks';

const LONG_TASK_CAP = 50;

export function PerfBudgetPanel() {
  const [budgets, setBudgets] = useState<BudgetResult[]>(() =>
    evaluateAllBudgets(perfTracker),
  );
  const [longTasks, setLongTasks] = useState<LongTaskInfo[]>([]);
  const [version, setVersion] = useState(0);

  // 订阅长任务,写入本地有界列表
  useEffect(() => {
    const cancel = observeLongTasks((info) => {
      setLongTasks((prev) => {
        const next = [...prev, info];
        if (next.length > LONG_TASK_CAP) next.splice(0, next.length - LONG_TASK_CAP);
        return next;
      });
    });
    return cancel;
  }, []);

  // 手动刷新预算快照(也可轮询)
  useEffect(() => {
    setBudgets(evaluateAllBudgets(perfTracker));
  }, [version]);

  useEffect(() => {
    const h = window.setInterval(() => setVersion((v) => v + 1), 3000);
    return () => window.clearInterval(h);
  }, []);

  const passed = useMemo(() => budgets.filter((b) => b.pass).length, [budgets]);
  const violated = useMemo(() => budgets.filter((b) => b.samples > 0 && !b.pass), [budgets]);
  const unmeasured = useMemo(() => budgets.filter((b) => b.samples === 0), [budgets]);

  // 无预算指标只展示 p95 与样本数,不参与通过率
  const observed = useMemo(
    () =>
      OBSERVED_METRICS.map((m) => {
        const values = perfTracker.samples(m.key).map((s) => s.durationMs);
        return {
          ...m,
          samples: values.length,
          p95: Math.round(percentile(values, 95) * 10) / 10,
        };
      }),
    // version 变化时重新采样
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [version],
  );

  return (
    <div className="perf-panel">
      <div className="perf-summary">
        <span>预算 {passed}/{budgets.length} 通过</span>
        {unmeasured.length > 0 ? (
          <span className="perf-warn">{unmeasured.length} 项无样本(不计为通过)</span>
        ) : null}
        {longTasks.length > 0 ? (
          <span className="perf-warn">长任务 {longTasks.length} 次</span>
        ) : null}
        <button type="button" className="btn xs" onClick={() => setVersion((v) => v + 1)}>
          刷新
        </button>
      </div>

      <ul className="perf-budgets">
        {budgets.map((b) => {
          const ratio = b.budget > 0 ? Math.min(b.p95 / b.budget, 1.5) : 0;
          const cls = b.samples === 0 ? 'none' : b.pass ? 'pass' : 'fail';
          return (
            <li key={b.key} className={`perf-budget ${cls}`}>
              <div className="perf-budget-head">
                <span className="perf-budget-label" title={b.key}>{b.label}</span>
                <span className="perf-budget-val">
                  {b.samples === 0
                    ? '无样本'
                    : `p95 ${b.p95}ms / 预算 ${b.budget}ms`}
                </span>
              </div>
              <div className="perf-budget-bar" role="progressbar" aria-valuenow={Math.round(ratio * 100)} aria-valuemin={0} aria-valuemax={150}>
                <div
                  className="perf-budget-fill"
                  style={{ width: `${Math.round(ratio * 100)}%` }}
                />
                <div className="perf-budget-budgetline" />
              </div>
              <div className="perf-budget-meta">{b.samples} 个样本</div>
            </li>
          );
        })}
      </ul>

      <div className="perf-observed">
        <div className="perf-section-title">观测指标(无预算)</div>
        <ul className="perf-observed-list">
          {observed.map((o) => (
            <li key={o.key} className="perf-observed-item">
              <span className="perf-observed-label" title={o.key}>{o.label}</span>
              <span className="perf-observed-val">
                {o.samples === 0 ? '无样本' : `p95 ${o.p95}ms · ${o.samples} 个样本`}
              </span>
            </li>
          ))}
        </ul>
      </div>

      {longTasks.length > 0 ? (
        <div className="perf-longtasks">
          <div className="perf-section-title">最近长任务(主线程阻塞 &gt;50ms)</div>
          <ul className="perf-longtask-list">
            {longTasks
              .slice()
              .reverse()
              .slice(0, 15)
              .map((t, i) => (
                <li key={i} className="perf-longtask">
                  <span className="perf-longtask-dur">{Math.round(t.durationMs)}ms</span>
                  <span className="perf-longtask-time">t={Math.round(t.startTime)}ms</span>
                </li>
              ))}
          </ul>
        </div>
      ) : null}

      {violated.length === 0 && unmeasured.length === 0 ? (
        <div className="perf-allgood">全部预算在限内。</div>
      ) : null}
    </div>
  );
}
