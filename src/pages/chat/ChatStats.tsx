//! 会话头部状态区:Token / 工具次数,以及「···」里的模型与 Token 明细。
//!
//! 缓存显示三态(命中 / 未命中 / 未知 N 次):厂商未上报缓存时显示「未知」,
//! 绝不折叠成「0 命中」。明细拆成多行展示,窄窗口下不会挤成一条被裁掉。

import { useEffect, useMemo, useState } from 'react';
import { IconMore } from '../../components/icons';
import { collectSessionTraces } from '../../lib/toolTrace';
import { useMessagesStore } from '../../stores/messages';
import { useProvidersStore } from '../../stores/providers';
import * as ipc from '../../lib/ipc';

/** 状态详情的一行(标签 + 值);未知态用「未知」占位,不写 0。 */
type StatRow = [string, string];

/**
 * Token 三态行:命中 / 未命中 / 未知(N 次)。
 *
 * - 已上报缓存的请求为 0 且有未知请求时,命中与未命中都显示「未知」而非 0;
 * - 未知请求数单独一行,便于判断「命中 + 未命中 ≠ 输入」的原因。
 */
export function cacheTokenRows(usage: ipc.SessionUsageStats | null): StatRow[] {
  if (!usage) {
    return [
      ['命中', '—'],
      ['未命中', '—'],
    ];
  }
  const fmt = ipc.formatTokens;
  const reported = usage.reported_requests ?? 0;
  const known = reported > 0;
  const rows: StatRow[] = [
    ['命中', known ? fmt(usage.cached_tokens) : '未知'],
    ['未命中', known ? fmt(usage.uncached_tokens) : '未知'],
  ];
  if ((usage.cache_unknown_requests ?? 0) > 0) {
    rows.push(['未知', `${usage.cache_unknown_requests} 次`]);
  }
  return rows;
}

/** 状态详情弹出层(纯展示,便于单测覆盖未知态)。 */
export function ChatStatsDetail({
  usage,
  fallbackTokens,
  model,
  toolCount,
}: {
  usage: ipc.SessionUsageStats | null;
  fallbackTokens: number;
  model: string;
  toolCount: number;
}) {
  const fmt = ipc.formatTokens;
  const total = usage ? fmt(usage.total_tokens) : fmt(fallbackTokens);
  return (
    <div className="set-pop hs-more-pop">
      <div className="hs-more-row">
        <span className="hs-more-k">模型</span>
        <span className="hs-more-v">{model}</span>
      </div>
      {cacheTokenRows(usage).map(([label, value]) => (
        <div className="hs-more-row" key={label}>
          <span className="hs-more-k">{label}</span>
          <span className="hs-more-v">{value}</span>
        </div>
      ))}
      <div className="hs-more-row">
        <span className="hs-more-k">合计</span>
        <span className="hs-more-v">{total}</span>
      </div>
      <div className="hs-more-row">
        <span className="hs-more-k">工具</span>
        <span className="hs-more-v">{toolCount} 次</span>
      </div>
    </div>
  );
}

export function ChatStats({ sessionId, modelName }: { sessionId: string; modelName?: string }) {
  const current = useProvidersStore((s) => s.current);
  const statMessages = useMessagesStore((s) => s.bySession[sessionId]);
  const [open, setOpen] = useState(false);

  const tokens = useMemo(() => (statMessages ?? []).reduce((n, m) => n + (m.tokens || 0), 0), [statMessages]);
  const toolCount = useMemo(() => collectSessionTraces(statMessages ?? []).length, [statMessages]);

  const [usage, setUsage] = useState<ipc.SessionUsageStats | null>(null);
  useEffect(() => {
    if (!sessionId) return;
    let cancelled = false;
    ipc
      .sessionUsageStats(sessionId)
      .then((s) => !cancelled && setUsage(s.requests > 0 ? s : null))
      .catch(() => !cancelled && setUsage(null));
    return () => {
      cancelled = true;
    };
  }, [sessionId, statMessages]);

  const fmt = ipc.formatTokens;
  const totalText = usage ? fmt(usage.total_tokens) : fmt(tokens);
  const cacheRows = cacheTokenRows(usage);
  const tokensText = [...cacheRows, ['合计', totalText]].map(([k, v]) => `${k} ${v}`).join(' · ');

  // 顶栏直接平铺三态:命中 / 未命中 / 合计;未知态(厂商未上报缓存时)只显示合计
  const hit = cacheRows.find(([k]) => k === '命中')?.[1];
  const miss = cacheRows.find(([k]) => k === '未命中')?.[1];
  const known = hit !== '未知' && miss !== '未知' && hit !== '—' && miss !== '—';

  return (
    <>
      <span className="hs-item hs-tokens" title={`本会话成功请求的 Token:${tokensText}`}>
        {known ? (
          <>
            <span className="hs-t">
              <span className="hs-t-k">命中</span>
              <span className="hs-t-v">{hit}</span>
            </span>
            <span className="hs-t">
              <span className="hs-t-k">未命中</span>
              <span className="hs-t-v">{miss}</span>
            </span>
          </>
        ) : null}
        <span className="hs-t hs-t--total">
          <span className="hs-t-k">合计</span>
          <span className="hs-t-v">{totalText}</span>
        </span>
      </span>
      <span className="hs-item hs-tools" title="本会话工具调用次数">
        工具 {toolCount}
      </span>
      <div className="hs-more-wrap">
        <button type="button" className="icon-btn" title="状态详情" onClick={() => setOpen((v) => !v)}>
          <IconMore size={14} />
        </button>
        {open && (
          <>
            <div
              style={{ position: 'fixed', inset: 0, zIndex: 'var(--z-menu)' }}
              onClick={() => setOpen(false)}
            />
            <ChatStatsDetail
              usage={usage}
              fallbackTokens={tokens}
              model={modelName ?? current?.model ?? '未配置'}
              toolCount={toolCount}
            />
          </>
        )}
      </div>
    </>
  );
}
