import { readFile } from 'node:fs/promises';

/**
 * 报告趋势(A3):与基线报告对比通过率、耗时与分类表现。
 *
 * 基线由 `--baseline <report.json>` 显式给出;没给就返回 null ——
 * 不做「自动找最新报告」这种隐式行为,避免不同机器/不同任务集之间误比。
 */
export async function loadBaseline(path) {
  if (!path) return null;
  const source = await readFile(path, 'utf8');
  const report = JSON.parse(source);
  if (!report || !Array.isArray(report.results)) {
    throw new Error(`baseline report is not usable: ${path}`);
  }
  return report;
}

function byCategory(results) {
  const map = {};
  for (const result of results) {
    const key = result.category ?? 'unknown';
    const row = map[key] ?? { total: 0, passed: 0 };
    row.total += 1;
    if (result.passed) row.passed += 1;
    map[key] = row;
  }
  return map;
}

function rate(row) {
  return row && row.total > 0 ? row.passed / row.total : 0;
}

export function buildTrend(baseline, current) {
  if (!baseline) return null;
  const baseSummary = baseline.summary ?? { total: 0, passed: 0, durationMs: 0 };
  const baseRate = rate(baseSummary);
  const currentRate = rate(current.summary);
  const baseCats = byCategory(baseline.results);
  const currentCats = byCategory(current.results);
  const categories = {};
  for (const name of new Set([...Object.keys(baseCats), ...Object.keys(currentCats)])) {
    const base = rate(baseCats[name]);
    const now = rate(currentCats[name]);
    categories[name] = {
      current: Number(now.toFixed(4)),
      baseline: Number(base.toFixed(4)),
      delta: Number((now - base).toFixed(4)),
    };
  }
  return {
    generatedAt: baseline.generatedAt ?? null,
    passRateDelta: Number((currentRate - baseRate).toFixed(4)),
    durationMsDelta: (current.summary.durationMs ?? 0) - (baseSummary.durationMs ?? 0),
    categories,
  };
}

/** 报告里的分类汇总(不依赖基线,便于逐次对比)。 */
export function categorySummary(results) {
  const out = {};
  for (const [name, row] of Object.entries(byCategory(results))) {
    out[name] = { ...row, passRate: Number(rate(row).toFixed(4)) };
  }
  return out;
}
