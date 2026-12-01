//! 单次 run 预算的前端输入规范化；0 始终表示不限。

export function clampRunTokenBudget(value: number): number {
  if (!Number.isFinite(value) || value <= 0) return 0;
  return Math.min(Number.MAX_SAFE_INTEGER, Math.floor(value));
}

export function runCostYuanToNano(value: number): number {
  if (!Number.isFinite(value) || value <= 0) return 0;
  return Math.min(Number.MAX_SAFE_INTEGER, Math.round(value * 1_000_000_000));
}

export function runCostNanoToYuanInput(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return '0';
  return (value / 1_000_000_000).toFixed(9).replace(/\.?0+$/, '');
}
