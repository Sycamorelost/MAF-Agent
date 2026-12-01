import { describe, expect, it } from 'vitest';
import { clampRunTokenBudget, runCostNanoToYuanInput, runCostYuanToNano } from './runBudget';

describe('单次 run 预算输入', () => {
  it('0 不限，负数与非法值归零', () => {
    expect(clampRunTokenBudget(0)).toBe(0);
    expect(clampRunTokenBudget(-10)).toBe(0);
    expect(clampRunTokenBudget(Number.NaN)).toBe(0);
    expect(runCostYuanToNano(Infinity)).toBe(0);
    expect(runCostYuanToNano(-0.1)).toBe(0);
  });

  it('token 取整，元与纳元按 1e9 转换', () => {
    expect(clampRunTokenBudget(100.9)).toBe(100);
    expect(runCostYuanToNano(1.5)).toBe(1_500_000_000);
    expect(runCostNanoToYuanInput(1_500_000_000)).toBe('1.5');
    expect(runCostNanoToYuanInput(1)).toBe('0.000000001');
  });
});
