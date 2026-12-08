//! R3 证据表与强制引用(场景页)。
//!
//! 证据按加入顺序编号 [1..n];检查最新回复是否逐条引用、是否引用了不存在的编号。

import { useEffect, useMemo, useState } from 'react';
import { citationReport, evidenceLines, type EvidenceEntry } from '../../lib/evidence';
import { useEvidenceStore } from '../../stores/evidence';

const EMPTY: EvidenceEntry[] = [];

export function EvidenceCard({ sessionId, latestReply }: { sessionId: string; latestReply: string }) {
  const entries = useEvidenceStore((s) => s.bySession[sessionId] ?? EMPTY);
  const load = useEvidenceStore((s) => s.load);
  const add = useEvidenceStore((s) => s.add);
  const remove = useEvidenceStore((s) => s.remove);

  const [claim, setClaim] = useState('');
  const [source, setSource] = useState('');
  const [url, setUrl] = useState('');
  const [msg, setMsg] = useState<string | null>(null);

  useEffect(() => {
    load(sessionId);
  }, [sessionId, load]);

  const report = useMemo(() => citationReport(latestReply, entries), [latestReply, entries]);

  const addEntry = () => {
    if (!claim.trim() || !source.trim()) {
      setMsg('论点与来源都必填');
      return;
    }
    add(sessionId, claim, source, url);
    setClaim('');
    setSource('');
    setUrl('');
    setMsg(null);
  };

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(evidenceLines(entries).join('\n'));
      setMsg('证据表已复制');
    } catch {
      setMsg('复制失败,请手动选择');
    }
  };

  return (
    <div className="dwb-card">
      <div className="dwb-card-head">
        <span className="dwb-card-title">证据表</span>
        <span className={`dwb-chip ${report.ok ? 'ok' : entries.length > 0 ? 'warn' : ''}`}>
          证据 {entries.length} 条
        </span>
        <span className="sp" />
        <button type="button" className="btn xs" disabled={entries.length === 0} onClick={() => void copy()}>
          复制
        </button>
      </div>

      <div className="scn-evidence-form">
        <input value={claim} onChange={(e) => setClaim(e.target.value)} placeholder="论点/结论" aria-label="论点" />
        <input value={source} onChange={(e) => setSource(e.target.value)} placeholder="来源(标题/机构/日期)" aria-label="来源" />
        <input value={url} onChange={(e) => setUrl(e.target.value)} placeholder="链接或路径(可空)" aria-label="链接" />
        <button type="button" className="btn xs" onClick={addEntry}>
          添加
        </button>
      </div>

      {entries.length === 0 ? (
        <div className="dwb-muted">先登记证据;正文写完后用 [1] [2] 引用,检查会指出未引用与无效编号。</div>
      ) : (
        <ul className="scn-evidence-list">
          {entries.map((e, i) => (
            <li key={e.id} className="scn-evidence-row">
              <span className="scn-evidence-num">[{i + 1}]</span>
              <span className="scn-evidence-claim" title={e.claim}>
                {e.claim}
              </span>
              <span className="scn-evidence-source" title={`${e.source} ${e.url}`}>
                {e.source}
              </span>
              <button type="button" className="btn xs" onClick={() => remove(sessionId, e.id)}>
                删
              </button>
            </li>
          ))}
        </ul>
      )}

      <div className="scn-sub-title">最新回复引用检查</div>
      {entries.length === 0 ? (
        <div className="dwb-muted">证据表为空,暂无法检查引用。</div>
      ) : !latestReply.trim() ? (
        <div className="dwb-muted">还没有助手回复可供检查。</div>
      ) : (
        <div className="scn-citation">
          <div className={report.ok ? 'dwb-ok' : 'dwb-warn'}>
            {report.ok
              ? `引用完整:正文引用了 ${report.cited.length} 条证据`
              : report.cited.length === 0
                ? '正文没有引用任何证据'
                : `有 ${report.unresolved.length} 个引用编号不存在`}
          </div>
          {report.unresolved.length > 0 ? (
            <div className="dwb-err">无效编号:{report.unresolved.map((n) => `[${n}]`).join(' ')}</div>
          ) : null}
          {report.uncited.length > 0 ? (
            <div className="dwb-muted">未被引用:{report.uncited.map((n) => `[${n}]`).join(' ')}</div>
          ) : null}
        </div>
      )}
      {msg ? <div className="dwb-muted">{msg}</div> : null}
    </div>
  );
}
