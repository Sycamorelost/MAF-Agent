import { useCallback, useEffect, useState } from 'react';
import { reviewExport, reviewSummary, type ReviewData, type ReviewRisk } from '../../lib/ipc/review';
import { IconRefresh } from '../../components/icons';
import { HunkReview } from './HunkReview';
import '../../styles/review.css';

const LEVEL_LABEL: Record<string, string> = { high: '高', medium: '中', low: '低' };

function riskKey(r: ReviewRisk): string {
  return `${r.rule_id ?? ''}:${r.file}:${r.line ?? ''}:${r.reason}`;
}

function RiskItem({ risk }: { risk: ReviewRisk }) {
  return (
    <li className={`review-risk ${risk.level}${risk.blocking ? ' blocking' : ''}`}>
      <span className="review-level">{LEVEL_LABEL[risk.level] ?? risk.level}</span>
      <span className="review-risk-body">
        <span className="review-risk-file" title={risk.rule_id ? `规则:${risk.rule_id}` : undefined}>
          {risk.file}
          {risk.line ? `:${risk.line}` : ''}
        </span>
        <span className="review-risk-reason">{risk.reason}</span>
        {risk.suggestion && <span className="review-risk-tip">建议:{risk.suggestion}</span>}
      </span>
    </li>
  );
}

/**
 * N4/P7:评审卡 —— 本轮改了什么、风险在哪、证据是什么。
 *
 * 数据来自检查点(变更文件)+ 分层规则(静态扫描 / 改动结构 / 验证证据)+ 工具日志;
 * `blocking` 风险未处理前不判「可交付」;有改动但没跑测试时显式列在「未验证」。
 * 后端未返回分层数据时退回扁平列表,保持旧版行为。
 */
export function ReviewCard({ sessionId }: { sessionId: string }) {
  const [data, setData] = useState<ReviewData | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [exported, setExported] = useState<string | null>(null);
  const [reviewPath, setReviewPath] = useState<string | null>(null);

  const load = useCallback(async () => {
    setBusy(true);
    try {
      setData(await reviewSummary(sessionId));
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
      const path = await reviewExport(sessionId);
      setExported(path);
    } catch (e) {
      setError(`导出失败:${e instanceof Error ? e.message : String(e)}`);
    }
  };

  const high = data?.risks.filter((r) => r.level === 'high').length ?? 0;
  const layers = data?.layers ?? [];
  const layered = layers.length > 0;
  return (
    <section className="review-card">
      <header className="review-head">
        <span className="review-title">评审本轮</span>
        <span className="review-stats">
          变更 {data?.changed.length ?? 0} · 风险 {data?.risks.length ?? 0}
          {high > 0 ? `(${high} 高)` : ''} · 证据 {data?.evidence.length ?? 0}
        </span>
        {data && data.blocking > 0 && (
          <span className="review-blocking" title="阻断项未处理前,本轮结论不算可交付">
            阻断 {data.blocking} 项
          </span>
        )}
        <span className="review-actions">
          <button
            type="button"
            className="review-btn"
            onClick={() => void load()}
            disabled={busy}
            title="重新评审"
          >
            <IconRefresh size={12} />
          </button>
          <button
            type="button"
            className="review-btn"
            onClick={() => void onExport()}
            disabled={!data}
            title="导出追踪 JSON"
          >
            导出
          </button>
        </span>
      </header>

      {error && <div className="review-error">{error}</div>}
      {exported && <div className="review-note">已导出:{exported}</div>}

      {data && data.unverified.length > 0 && (
        <div className="review-unverified">未验证:{data.unverified.join(';')}</div>
      )}

      {data && data.changed.length === 0 && <div className="review-empty">本轮没有文件改动,无需评审。</div>}

      {data && data.changed.length > 0 && (
        <ul className="review-files">
          {data.changed.map((f) => (
            <li key={f.path}>
              <span className="review-file">{f.path}</span>
              <span className="review-size">
                {f.binary ? '二进制' : `${Math.max(1, Math.round(f.size / 1024))} KB`}
              </span>
              {!f.binary && data.checkpoint_id && (
                <button
                  type="button"
                  className="review-btn"
                  onClick={() => setReviewPath((p) => (p === f.path ? null : f.path))}
                >
                  {reviewPath === f.path ? '收起' : '逐 hunk'}
                </button>
              )}
            </li>
          ))}
        </ul>
      )}

      {reviewPath && data?.checkpoint_id && (
        <HunkReview checkpointId={data.checkpoint_id} path={reviewPath} onApplied={() => void load()} />
      )}

      {data && data.risks.length > 0 && layered && (
        <div className="review-layers">
          {layers.map((layer) => (
            <section className="review-layer" key={layer.id} aria-label={layer.label}>
              <header className="review-layer-head">
                <span className="review-layer-title">{layer.label}</span>
                <span className="review-layer-count">{layer.count}</span>
              </header>
              <ul className="review-risks">
                {layer.risks.map((r) => (
                  <RiskItem key={riskKey(r)} risk={r} />
                ))}
              </ul>
            </section>
          ))}
        </div>
      )}

      {data && data.risks.length > 0 && !layered && (
        <ul className="review-risks">
          {data.risks.map((r) => (
            <RiskItem key={riskKey(r)} risk={r} />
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
