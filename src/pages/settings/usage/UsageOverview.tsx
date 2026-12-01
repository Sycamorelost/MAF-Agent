//! 用量统计 · 总览卡片(从 UsageView 原样拆出,零行为变更)。

import * as ipc from '../../../lib/ipc';
import type { UsageData } from '../useUsageData';
import { fmtCostNano, fmtNum, pct } from './format';
import { RunBudgetControls } from './RunBudgetControls';

/** 本地自然日 YYYY-MM-DD(offsetDays 为偏移天数)。 */
function localDate(offsetDays = 0): string {
  const d = new Date();
  d.setDate(d.getDate() + offsetDays);
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

/** 快捷区间:offset 为起始日相对今天的天数(含今天共 span 个自然日)。 */
const PRESETS: { key: string; label: string; span: number }[] = [
  { key: 'today', label: '今天', span: 1 },
  { key: 'yesterday', label: '昨天', span: 1 },
  ...([7, 30, 90] as const).map((d) => ({ key: `d${d}`, label: `近 ${d} 天`, span: d })),
];

export function UsageOverview({ data }: { data: UsageData }) {
  // 每次渲染现算,避免跨零点后「今天/昨天」仍是旧日期
  const today = localDate(0);
  const yesterday = localDate(-1);
  const totals = data.summary?.totals;
  const failRate =
    totals && totals.requests > 0 ? `${((totals.failed / totals.requests) * 100).toFixed(1)}%` : '0%';
  const avgFirst = totals?.avg_first_token_ms != null ? `${totals.avg_first_token_ms} ms` : '—';
  const cacheBase = (totals?.cached_tokens ?? 0) + (totals?.uncached_input_tokens ?? 0);
  const cacheRate = totals && cacheBase > 0 ? pct(totals.cache_hit_rate) : '—';

  const hasHours = data.range.hourFrom != null || data.range.hourTo != null;
  /** 快捷区间对应的起止自然日:统一用显式日期,保证「生效」文案与输入框一致。 */
  const presetDates = (key: string, span: number): { from: string; to: string } => {
    const end = key === 'yesterday' ? yesterday : today;
    const start = key === 'yesterday' ? yesterday : localDate(-(span - 1));
    return { from: start, to: end };
  };
  const presetActive = (key: string, span: number): boolean => {
    if (hasHours) return false;
    const { from, to } = presetDates(key, span);
    return data.range.fromDate === from && data.range.toDate === to;
  };
  const pickPreset = (key: string, span: number) => {
    const { from, to } = presetDates(key, span);
    data.setRange({ fromDate: from, toDate: to, hourFrom: null, hourTo: null });
    // 同步 days:热力图/成本复算等仍按 days 取窗口,避免与顶部快捷区间口径不一致
    data.setDays(span);
  };

  return (
    <div className="set-card">
      <div className="set-card-h">
        总览
        <span className="sp" />
        <div className="seg usage-preset-seg">
          {PRESETS.map((p) => (
            <button
              key={p.key}
              className={presetActive(p.key, p.span) ? 'on' : ''}
              onClick={() => pickPreset(p.key, p.span)}
            >
              {p.label}
            </button>
          ))}
        </div>
      </div>
      <div className="set-card-b">
        <div className="usage-metrics">
          <div className="usage-metric">
            <div className="v">{fmtNum(totals?.requests ?? 0)}</div>
            <div className="k">总请求数</div>
          </div>
          <div className="usage-metric">
            <div className="v">{ipc.formatTokens(totals?.tokens ?? 0)}</div>
            <div className="k">总 Token 用量</div>
          </div>
          <div className="usage-metric">
            <div className="v">{ipc.formatTokens(totals?.cached_tokens ?? 0)}</div>
            <div className="k">命中 Token(缓存)</div>
          </div>
          <div className="usage-metric">
            <div className="v">{ipc.formatTokens(totals?.uncached_input_tokens ?? 0)}</div>
            <div className="k">未命中 Token(输入)</div>
          </div>
          <div className="usage-metric">
            <div className="v">{cacheRate}</div>
            <div className="k">缓存命中率</div>
          </div>
          <div className="usage-metric">
            <div className="v">{failRate}</div>
            <div className="k">失败率(限流 {fmtNum(totals?.rate_limited ?? 0)} 次)</div>
          </div>
          <div className="usage-metric">
            <div className="v">{avgFirst}</div>
            <div className="k">平均首字延迟</div>
          </div>
          <div className="usage-metric">
            <div className="v">{fmtCostNano(totals?.cost_nano)}</div>
            <div className="k">
              总成本(按定价表估算)
              {totals && totals.successful_requests > 0 && (
                <>
                  {' '}
                  · 覆盖 {pct(totals.cost_coverage)}
                  {totals.uncosted_requests > 0 ? ` · 未计价 ${fmtNum(totals.uncosted_requests)} 次` : ''}
                </>
              )}
            </div>
          </div>
        </div>
        {totals && totals.uncosted_requests > 0 && (
          <div className="set-hint" style={{ marginTop: 8 }}>
            未计价请求:厂商未返回 input/output 拆分、或该模型无定价卡,成本不计入总额,避免显示成 ¥0 的假账。
          </div>
        )}
        {totals && totals.cache_unknown_requests > 0 && (
          <div className="set-hint" style={{ marginTop: 8 }}>
            {fmtNum(totals.cache_unknown_requests)} 次请求厂商未上报缓存用量,未计入命中率分母。
          </div>
        )}
        <RunBudgetControls />
      </div>
    </div>
  );
}
