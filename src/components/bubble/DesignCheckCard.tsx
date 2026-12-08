//! 对话内设计检查卡:解析 `design_check` 结果,展示违规 / 四态缺口 / 渲染采集。
//!
//! 数据来源是消息正文里的 maf-tool 块(重启后仍在),因此历史消息也能还原;
//! 「重新检查 / 重新采集」走 dev_design_audit / dev_preview_probe 两个只读 IPC。

import { useEffect, useMemo, useState } from 'react';
import { devDesignAudit, devPreviewProbe } from '../../lib/ipc/design';
import {
  parseDesignCheck,
  viewFromAudit,
  viewWithProbe,
  type DesignCheckView,
} from '../../lib/designCheck';

const COLLAPSED = 6;
const MAX_ROWS = 30;

function overflowCount(view: DesignCheckView): number {
  return (view.probe?.viewports ?? []).reduce((sum, v) => sum + v.overflow.length, 0);
}

function chip(text: string, tone: 'ok' | 'warn' | 'bad' | '' = '') {
  return <span className={`dwb-chip ${tone}`.trim()}>{text}</span>;
}

export function DesignCheckCard({
  text,
  sessionId,
  ok = true,
  url,
}: {
  text: string;
  sessionId?: string;
  /** 工具是否执行成功(失败时展示原始错误,不伪造结论) */
  ok?: boolean;
  /** 重新采集用的地址(来自工具参数) */
  url?: string | null;
}) {
  const parsed = useMemo(() => parseDesignCheck(text), [text]);
  const [view, setView] = useState(parsed);
  const [busy, setBusy] = useState<'audit' | 'probe' | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [expanded, setExpanded] = useState(false);

  useEffect(() => setView(parsed), [parsed]);

  const rerunAudit = async () => {
    if (!sessionId) return;
    setBusy('audit');
    setErr(null);
    try {
      const report = await devDesignAudit(null, sessionId);
      setView((v) => viewFromAudit(report, v));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(null);
    }
  };

  const rerunProbe = async () => {
    if (!url) return;
    setBusy('probe');
    setErr(null);
    try {
      const report = await devPreviewProbe(url, false, sessionId ?? null);
      setView((v) => viewWithProbe(report, v));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(null);
    }
  };

  const failed = !ok || !view.ok;
  const overflows = overflowCount(view);
  const violations = view.violations;
  const rows = expanded ? violations.slice(0, MAX_ROWS) : violations.slice(0, COLLAPSED);

  return (
    <div className="dwb-card">
      <div className="dwb-card-head">
        <span className="dwb-card-title">设计检查</span>
        {failed ? (
          <span className="dwb-chip bad">未完成</span>
        ) : (
          <>
            {chip(view.total > 0 ? `${view.total} 处硬编码` : '令牌通过', view.total > 0 ? 'warn' : 'ok')}
            {view.missingStates.length > 0 &&
              chip(`四态缺口 ${view.missingStates.length}`, 'warn')}
            {view.probe &&
              chip(
                view.probe.consoleErrors > 0 ? `控制台 ${view.probe.consoleErrors}` : '控制台 0',
                view.probe.consoleErrors > 0 ? 'bad' : 'ok',
              )}
            {view.probe && overflows > 0 && chip(`溢出 ${overflows}`, 'warn')}
          </>
        )}
        <span className="sp" />
        {sessionId ? (
          <button type="button" className="btn xs" disabled={busy !== null} onClick={() => void rerunAudit()}>
            {busy === 'audit' ? '检查中…' : '重新检查'}
          </button>
        ) : null}
        {url ? (
          <button type="button" className="btn xs" disabled={busy !== null} onClick={() => void rerunProbe()}>
            {busy === 'probe' ? '采集中…' : '重新采集'}
          </button>
        ) : null}
      </div>

      {failed ? (
        <div className="dwb-err" role="alert">
          {view.raw.trim() || '工具未返回内容'}
        </div>
      ) : (
        <>
          <div className="dwb-muted">
            CSS {view.cssFiles} 个 · {view.root || '当前工作区'}
            {view.truncated ? ' · 已截断,建议分批检查' : ''}
            {view.shown > 0 && view.shown !== view.total ? ` · 展示 ${view.shown}/${view.total}` : ''}
          </div>

          {rows.length > 0 ? (
            <ul className="scn-issue-list">
              {rows.map((v, i) => (
                <li key={`${v.file}-${v.line}-${i}`} className="warn">
                  <span className="scn-issue-kind">{v.kind}</span>
                  <code className="plan-file" title={v.snippet}>
                    {v.file}:{v.line}
                  </code>
                  <span>{v.value}</span>
                  <span className="dwb-muted">{v.hint}</span>
                </li>
              ))}
            </ul>
          ) : (
            <div className="dwb-ok">没有发现硬编码颜色 / 字号 / 间距 / 圆角。</div>
          )}
          {violations.length > COLLAPSED ? (
            <button
              type="button"
              className="btn xs"
              aria-expanded={expanded}
              onClick={() => setExpanded((v) => !v)}
            >
              {expanded
                ? '收起'
                : `展开其余 ${Math.min(violations.length, MAX_ROWS) - COLLAPSED} 处`}
            </button>
          ) : null}

          {view.missingStates.length > 0 ? (
            <>
              <div className="dwb-muted">四态缺口(静态关键词,最终以真实页面为准)</div>
              <ul className="scn-issue-list">
                {view.missingStates.map((s, i) => (
                  <li key={i} className="warn">
                    <span>{s}</span>
                  </li>
                ))}
              </ul>
            </>
          ) : null}

          {view.probe ? (
            <>
              <div className="dwb-muted">
                渲染采集 · {view.probe.title || '(无标题)'} · {view.probe.url}
              </div>
              <div className="dwb-chips">
                {view.probe.viewports.map((v) => (
                  <span key={v.width} className={`dwb-chip ${v.overflow.length ? 'warn' : 'ok'}`}>
                    {v.width}px · {v.overflow.length ? `溢出 ${v.overflow.length}` : '无溢出'} ·
                    按钮 {v.counts.buttons ?? '?'} · 四态{' '}
                    {Object.entries(v.states)
                      .filter(([, on]) => on === 'true')
                      .map(([k]) => k)
                      .join('/') || '无'}
                  </span>
                ))}
              </div>
              {view.probe.consoleSamples.length > 0 ? (
                <ul className="scn-issue-list">
                  {view.probe.consoleSamples.slice(0, 3).map((s, i) => (
                    <li key={i} className="bad">
                      <span>{s}</span>
                    </li>
                  ))}
                </ul>
              ) : null}
              {view.probe.a11y ? <div className="dwb-muted">a11y:{view.probe.a11y}</div> : null}
              {view.probe.screenshot ? (
                <div className="dwb-muted">截图:{view.probe.screenshot}</div>
              ) : null}
              {view.probe.notes.map((n, i) => (
                <div key={i} className="dwb-muted">
                  {n}
                </div>
              ))}
            </>
          ) : null}

          {view.probeError ? <div className="dwb-muted">渲染采集失败:{view.probeError}</div> : null}
          {!sessionId && !url ? (
            <div className="dwb-muted">无会话上下文:只能查看本次结果,不能重新检查。</div>
          ) : null}
        </>
      )}

      {err ? (
        <div className="dwb-err" role="alert">
          {err}
        </div>
      ) : null}
    </div>
  );
}
