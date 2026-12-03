import { describe, expect, it, vi } from 'vitest';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

import { UsageOverview } from './UsageOverview';
import { EMPTY_USAGE_RANGE, type UsageData } from '../useUsageData';
import type { UsageTotals } from '../../../lib/ipc';

// 仅验证渲染分支(node 环境用 renderToStaticMarkup,不需要 DOM)

const totals = (over: Partial<UsageTotals> = {}): UsageTotals => ({
  requests: 10,
  tokens: 1000,
  failed: 0,
  rate_limited: 0,
  avg_first_token_ms: 300,
  cost_nano: 0,
  successful_requests: 10,
  costed_requests: 0,
  uncosted_requests: 10,
  cost_coverage: 0,
  input_tokens: 500,
  output_tokens: 100,
  cached_tokens: 40,
  uncached_input_tokens: 60,
  cache_unknown_requests: 0,
  cache_hit_rate: 0.4,
  hit_requests: 2,
  reported_requests: 4,
  request_hit_rate: 0.5,
  legacy_requests: 0,
  ...over,
});

const data = (t: UsageTotals): UsageData => ({
  dim: 'model',
  days: 30,
  range: EMPTY_USAGE_RANGE,
  summary: { totals: t, groups: [] },
  entries: [],
  hours: [],
  health: {},
  drill: null,
  recalc: null,
  recalcBusy: false,
  setDays: () => {},
  setDim: () => {},
  setRange: () => {},
  setDrill: () => {},
  runRecalc: () => {},
});

const html = (t: UsageTotals) => renderToStaticMarkup(createElement(UsageOverview, { data: data(t) }));

describe('用量总览 · 缓存双口径', () => {
  it('主指标改名为缓存命中 Token 占比,并并列请求命中率', () => {
    const h = html(totals());
    expect(h).toContain('缓存命中 Token 占比');
    expect(h).toContain('40.0%');
    expect(h).toContain('请求命中率');
    expect(h).toContain('50.0%');
  });

  it('展示未知 Token 请求数并说明不计入分母', () => {
    const h = html(totals({ cache_unknown_requests: 7 }));
    expect(h).toContain('未知 Token(厂商未上报)');
    expect(h).toContain('7 次');
    expect(h).toContain('不计入命中 Token 占比与请求命中率的分母');
  });

  it('存在旧口径记录时给出条数提示', () => {
    const h = html(totals({ legacy_requests: 3 }));
    expect(h).toContain('含旧口径记录 3 条');
  });

  it('没有已上报缓存的请求时请求命中率显示占位符', () => {
    const h = html(
      totals({
        cached_tokens: 0,
        uncached_input_tokens: 0,
        reported_requests: 0,
        hit_requests: 0,
        cache_unknown_requests: 10,
      }),
    );
    expect(h).toContain('请求命中率');
    expect(h).not.toContain('100.0%');
  });
});
