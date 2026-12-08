import { useCallback, useEffect, useState } from 'react';
import * as ipc from '../../lib/ipc';
import { IconRefresh } from '../../components/icons';
import '../../styles/review.css';

const LEVEL_LABEL: Record<string, string> = { high: '高', medium: '中', low: '低' };

function riskKey(r: ipc.ReviewRisk): string {
  return `${r.file}:${r.line ?? ''}:${r.reason}`;
}

/**
 * N4:评审卡 —— 本轮改了什么、风险在哪、证据是什么。
 *
 * 数据来自检查点(变更文件)+ 静态扫描(风险)+ 工具日志(证据);
 * 有改动但没跑测试时显式列在「未验证」,不静默通过。可一键导出 OTLP 兼容 JSON。
 */
export function ReviewCard({ sessionId }: { sessionId: string }) {
  const [data, setData] = useState<ipc.ReviewData | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [exported, setExported] = useState<string | null>(null);

  const load = useCallback(async () => {
    setBusy(true);
    try {
      setData(await ipc.reviewSummary(sessionId));
      setError(null);
    } catch (e) {
      setError(`评审加载失败:${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setBusy(false);
    }
  }, [sessionId]);

  useEffect(() => {
    void load();
  }, [load]);

  const onExport = async () => {
    try {
      const path = await ipc.reviewExport(sessionId);
      setExported(path);
    } catch (e) {
      setError(`导出失败:${e instanceof Error ? e.message : String(e)}`);
    }
  };

  const high = data?.risks.filter((r) => r.level === 'high').length ?? 0;
  return (
    <section className="review-card">
      <header className="review-head">
        <span className="review-title">评审本轮</span>
        <span className="review-stats">
          变更 {data?.changed.length ?? 0} · 风险 {data?.risks.length ?? 0}
          {high > 0 ? `(${high} 高)` : ''} · 证据 {data?.evidence.length ?? 0}
        </span>
        <span className="review-actions">
          <button type="button" className="review-btn" onClick={() => void load()} disabled={busy} title="重新评审">
            <IconRefresh size={12} />
          </button>
          <button type="button" className="review-btn" onClick={() => void onExport()} disabled={!data} title="导出追踪 JSON">
            导出
          </button>
        </span>
      </header>

      {error && <div className="review-error">{error}</div>}
      {exported && <div className="review-note">已导出:{exported}</div>}

      {data && data.unverified.length > 0 && (
        <div className="review-unverified">未验证:{data.unverified.join(';')}</div>
      )}

      {data && data.changed.length === 0 && (
        <div className="review-empty">本轮没有文件改动,无需评审。</div>
      )}

      {data && data.changed.length > 0 && (
        <ul className="review-files">
          {data.changed.map((f) => (
            <li key={f.path}>
              <span className="review-file">{f.path}</span>
              <span className="review-size">
                {f.binary ? '二进制' : `${Math.max(1, Math.round(f.size / 1024))} KB`}
              </span>
            </li>
          ))}
        </ul>
      )}

      {data && data.risks.length > 0 && (
        <ul className="review-risks">
          {data.risks.map((r) => (
            <li key={riskKey(r)} className={`review-risk ${r.level}`}>
              <span className="review-level">{LEVEL_LABEL[r.level] ?? r.level}</span>
              <span className="review-risk-body">
                <span className="review-risk-file">
                  {r.file}
                  {r.line ? `:${r.line}` : ''}
                </span>
                <span className="review-risk-reason">{r.reason}</span>
                {r.suggestion && <span className="review-risk-tip">建议:{r.suggestion}</span>}
              </span>
            </li>
          ))}
        </ul>
      )}

      {data && data.evidence.length > 0 && (
        <div className="review-evidence">
          <span className="review-note">
            证据 {data.evidence.length} 条:{data.evidence[0].command}
            {data.evidence.length > 1 ? ' 等' : ''}
          </span>
        </div>
      )}
    </section>
  );
}
