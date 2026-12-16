//! C5 交付清单 + R4 产物验收(运行页)。
//!
//! 清单只认产物表的真实字段;验收只对可读文本文档做静态检查,
//! docx/pdf/图片不在前端硬解析,避免给出假结论。

import { useEffect, useMemo, useState } from 'react';
import type { DeliverableDto } from '../../lib/ipc/deliverable';
import { fsReadText } from '../../lib/ipc/fs';
import { checkDelivery, DEFAULT_REQUIRED } from '../../lib/devworkbench/deliveryChecklist';
import { auditDocument, type DocIssue } from '../../lib/devworkbench/docAudit';
import { mcpGetApprovalPolicy, mcpLoadConfig } from '../../lib/ipc/mcp';
import { findScenario } from '../../lib/scenarios/presets';
import { useDeliverablesStore } from '../../stores/deliverables';
import { useScenarioStore } from '../../stores/scenario';
import { useEvidenceStore } from '../../stores/evidence';
import { VersionPanel } from '../notes/VersionPanel';

const EMPTY: DeliverableDto[] = [];
const TEXT_DOC = /\.(md|markdown|html?|txt)$/i;

const ISSUE_LABEL: Record<DocIssue['kind'], string> = {
  heading: '标题',
  figure: '图表',
  table: '表格',
  formula: '公式',
  symbol: '符号表',
  citation: '引用',
  chart: '图表数据',
  stat: '统计字段',
  evidence: '证据核验',
  empty: '空文档',
};

export function DeliveryCard({ sessionId }: { sessionId: string }) {
  const list = useDeliverablesStore((s) => s.bySession[sessionId] ?? EMPTY);
  const load = useDeliverablesStore((s) => s.load);
  const scenarioId = useScenarioStore((s) => s.bySession[sessionId]);
  const loadScenario = useScenarioStore((s) => s.load);
  const evidence = useEvidenceStore((s) => s.bySession[sessionId]) ?? [];
  const loadEvidence = useEvidenceStore((s) => s.load);

  const [docPath, setDocPath] = useState('');
  const [issues, setIssues] = useState<DocIssue[] | null>(null);
  const [auditErr, setAuditErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [versionOpen, setVersionOpen] = useState(false);
  // ui_screenshot 是只读工具,内置工具开启(或完全信任)时随对话下发;仅 Windows 可用。
  // 不可用时截图项降级为建议,避免逼模型编造路径。
  const [screenshotTool, setScreenshotTool] = useState(false);

  useEffect(() => {
    let alive = true;
    const isWindows = typeof navigator !== 'undefined' && /windows/i.test(navigator.userAgent);
    Promise.all([mcpLoadConfig(), mcpGetApprovalPolicy()])
      .then(([cfg, policy]) => {
        if (alive) setScreenshotTool(isWindows && (cfg.builtin_tools !== false || policy.mode === 'full'));
      })
      .catch(() => {
        if (alive) setScreenshotTool(false);
      });
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => {
    void load(sessionId);
    loadScenario(sessionId);
    loadEvidence(sessionId);
  }, [sessionId, load, loadScenario, loadEvidence]);

  const scenario = scenarioId ? findScenario(scenarioId) : null;
  const required = scenario?.deliverables ?? DEFAULT_REQUIRED;
  const checklist = useMemo(
    () => checkDelivery(list, required, { screenshotTool }),
    [list, required, screenshotTool],
  );
  const docs = list.filter((d) => TEXT_DOC.test(d.path));

  const runAudit = async () => {
    if (!docPath) return;
    setBusy(true);
    setAuditErr(null);
    setIssues(null);
    try {
      const text = await fsReadText(docPath, undefined, undefined, sessionId);
      setIssues(auditDocument(text, evidence));
    } catch (e) {
      setAuditErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dwb-card">
      <div className="dwb-card-head">
        <span className="dwb-card-title">交付清单</span>
        <span className={`dwb-chip ${checklist.missing.length > 0 ? 'warn' : 'ok'}`}>
          {checklist.missing.length > 0 ? `缺 ${checklist.missing.length} 项` : '已齐全'}
        </span>
        <span className="sp" />
        <span className="dwb-muted">
          {scenario ? `场景:${scenario.title} · ` : ''}
          产物 {list.length} 个
        </span>
      </div>

      <ul className="scn-check-list">
        {checklist.rows.map((r) => {
          const need = required.includes(r.key);
          const degraded = checklist.degraded.includes(r.key);
          return (
            <li key={r.key} className={`scn-check-row ${r.present ? 'ok' : need && !degraded ? 'miss' : ''}`}>
              <span className="scn-check-label">{r.label}</span>
              <span className="scn-check-state">
                {r.present ? '已交付' : degraded ? '建议' : need ? '缺失' : '可选'}
              </span>
              <span className="scn-check-hint" title={r.evidence[0] ?? r.hint}>
                {r.present ? r.evidence[0] : r.hint}
              </span>
            </li>
          );
        })}
      </ul>

      {checklist.degraded.includes('screenshot') ? (
        <div className="dwb-muted">
          截图工具未随对话下发(需内置工具开启;仅 Windows),「截图」已降级为建议,不计入缺失。
        </div>
      ) : null}

      {checklist.missing.length > 0 ? (
        <div className="dwb-muted">
          补齐方式:让 Agent 生成对应产物,或用 `present` 登记;缺失项会在交付前提示。
        </div>
      ) : null}

      <div className="scn-sub-title">文档验收</div>
      {docs.length === 0 ? (
        <div className="dwb-muted">暂无可验收的文本文档(md/html/txt)。</div>
      ) : (
        <>
          <div className="scn-inline">
            <select value={docPath} onChange={(e) => setDocPath(e.target.value)} aria-label="选择待验收文档">
              <option value="">选择文档…</option>
              {docs.map((d) => (
                <option key={d.id} value={d.path}>
                  {d.name || d.path}
                </option>
              ))}
            </select>
            <button
              type="button"
              className="btn xs"
              disabled={!docPath || busy}
              onClick={() => void runAudit()}
            >
              {busy ? '验收中…' : '验收'}
            </button>
            <button
              type="button"
              className="btn xs"
              disabled={!docPath || busy}
              onClick={() => setVersionOpen(true)}
              title="文本产物版本历史:快照、行级 diff、恢复"
            >
              版本
            </button>
          </div>
          {auditErr ? (
            <div className="dwb-err" role="alert">
              {auditErr}
            </div>
          ) : null}
          {issues ? (
            issues.length === 0 ? (
              <div className="dwb-ok">结构检查通过:标题、图/表/公式编号、符号表与引用均正常。</div>
            ) : (
              <ul className="scn-issue-list">
                {issues.map((i, idx) => (
                  <li key={idx} className={i.level === 'error' ? 'bad' : 'warn'}>
                    <span className="scn-issue-kind">
                      {i.level === 'error' ? '阻断' : '提示'}:{ISSUE_LABEL[i.kind]}
                    </span>
                    <span>{i.message}</span>
                    {i.line ? <span className="dwb-muted">L{i.line}</span> : null}
                  </li>
                ))}
              </ul>
            )
          ) : null}
        </>
      )}
      {versionOpen && docPath && (
        <VersionPanel
          kind="deliverable"
          docId={docPath}
          path={docPath}
          label={docs.find((d) => d.path === docPath)?.name || docPath}
          sessionId={sessionId}
          onClose={() => setVersionOpen(false)}
        />
      )}
    </div>
  );
}
