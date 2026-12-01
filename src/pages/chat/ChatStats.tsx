//! 会话头部状态区:Token / 工具次数,以及「···」里的模型与 Token 明细。
//!
//! 明细拆成多行展示(命中 / 未命中 / 合计),窄窗口下不会挤成一条被裁掉。

import { useEffect, useMemo, useState } from 'react';
import { IconMore } from '../../components/icons';
import { collectSessionTraces } from '../../lib/toolTrace';
import { useMessagesStore } from '../../stores/messages';
import { useProvidersStore } from '../../stores/providers';
import * as ipc from '../../lib/ipc';

export function ChatStats({ sessionId }: { sessionId: string }) {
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
  /** 命中 / 未命中 / 合计各占一行,值可换行 */
  const tokenRows = usage
    ? [
        ['命中', fmt(usage.cached_tokens)],
        ['未命中', fmt(usage.uncached_tokens)],
        ['合计', fmt(usage.total_tokens)],
      ]
    : [
        ['命中', '—'],
        ['未命中', '—'],
        ['合计', fmt(tokens)],
      ];
  const tokensText = tokenRows.map(([k, v]) => `${k} ${v}`).join(' · ');

  return (
    <>
      <span className="hs-item hs-tokens" title={`本会话成功请求的 Token:${tokensText}`}>
        Token {usage ? fmt(usage.total_tokens) : fmt(tokens)}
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
            <div className="set-pop hs-more-pop">
              <div className="hs-more-row">
                <span className="hs-more-k">模型</span>
                <span className="hs-more-v">{current?.model ?? '未配置'}</span>
              </div>
              {tokenRows.map(([label, value]) => (
                <div className="hs-more-row" key={label}>
                  <span className="hs-more-k">{label}</span>
                  <span className="hs-more-v">{value}</span>
                </div>
              ))}
              <div className="hs-more-row">
                <span className="hs-more-k">工具</span>
                <span className="hs-more-v">{toolCount} 次</span>
              </div>
            </div>
          </>
        )}
      </div>
    </>
  );
}
