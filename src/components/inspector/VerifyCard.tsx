//! M5 验证卡(§8.4)—— 在「运行」页展示最小验证集合与诚实结论。
//!
//! 结论口径完全走 verifyReport.deriveOverall:
//! - 没跑过 → 未运行(不能算通过)
//! - 任一步非 0 退出 → 失败
//! - 缺脚本 → 不列可运行项,UI 直接说明「未发现脚本」

import { useEffect, useMemo, useState } from 'react';
import { useProjectProfileStore } from '../../stores/projectProfile';
import { useDevPlanStore } from '../../stores/devPlan';
import { planVerifySteps } from '../../lib/devworkbench/verifySteps';
import { contractVerifySpecs, normalizeCommand } from '../../lib/devworkbench/planContract';
import { runVerifyCommand, toFailureDigest, type VerifyRunResult } from '../../lib/devworkbench/verifyRunner';
import { buildVerifyReport, summarizeReport, type VerifyStep } from '../../lib/devworkbench/verifyReport';
import { todoAppend } from '../../lib/ipc/session';
import { ImpactBlock } from './ImpactBlock';

const STATUS_TEXT: Record<VerifyStep['status'], string> = {
  passed: '通过',
  failed: '失败',
  skipped: '跳过',
  not_run: '未运行',
  partial: '部分可用',
};

const CHIP_CLASS: Record<VerifyStep['status'], string> = {
  passed: 'ok',
  failed: 'bad',
  skipped: '',
  not_run: '',
  partial: 'warn',
};

const SUMMARY_CLASS: Record<VerifyStep['status'], string> = {
  passed: 'ok',
  failed: 'err',
  skipped: '',
  not_run: '',
  partial: 'warn',
};

export function VerifyCard({ root, sessionId = null }: { root: string | null; sessionId?: string | null }) {
  const profile = useProjectProfileStore((s) => (root ? (s.byRoot[root]?.profile ?? null) : null));
  const load = useProjectProfileStore((s) => s.load);
  const contract = useDevPlanStore((s) => s.contract);
  const plan = useDevPlanStore((s) => s.plan);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [results, setResults] = useState<Record<string, VerifyRunResult>>({});
  const [running, setRunning] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [todoMsg, setTodoMsg] = useState<{ key: string; ok: boolean; text: string } | null>(null);

  useEffect(() => {
    void load(root);
  }, [root, load]);

  // C1:批准后的计划契约命令并入验证步骤;与脚本步骤同命令时只保留脚本那条(避免跑两遍)
  const specs = useMemo(() => {
    const base = planVerifySteps(profile);
    const taken = new Set(base.filter((s) => s.command).map((s) => normalizeCommand(s.command!)));
    const extra = contractVerifySpecs(contract).filter(
      (s) => s.command && !taken.has(normalizeCommand(s.command)),
    );
    return [...base, ...extra];
  }, [profile, contract]);
  const runnable = specs.filter((s) => s.command);

  // 画像就绪后把推荐步骤设为默认勾选(只初始化一次,不覆盖用户手动调整)
  useEffect(() => {
    if (runnable.length === 0) return;
    setSelected((prev) =>
      prev.size > 0 ? prev : new Set(runnable.filter((s) => s.recommended).map((s) => s.key)),
    );
  }, [runnable]);

  const steps: VerifyStep[] = specs.map((s) => {
    const r = results[s.key];
    return {
      key: s.key,
      label: s.label,
      status: r ? (r.status === 'passed' ? 'passed' : 'failed') : 'not_run',
      executed: Boolean(r),
      duration_ms: r?.durationMs,
      detail:
        r && r.status === 'failed' ? toFailureDigest(s.command ?? s.key, r).excerpt.slice(0, 240) : undefined,
    };
  });
  const report = buildVerifyReport({
    steps,
    // 失败摘要必须真实传进去:否则总结会显示「验证失败:0 个失败项」(实机已复现该矛盾)
    failures: specs
      .filter((s) => results[s.key]?.status === 'failed')
      .map((s) => toFailureDigest(s.command ?? s.key, results[s.key])),
  });
  const summary = summarizeReport(report);

  // C4:失败步骤一键回灌为待办。内容里带命令与关联文件,避免出现「修一下」这种没有上下文的待办。
  const pushTodo = async (key: string) => {
    if (!sessionId) return;
    const spec = specs.find((s) => s.key === key);
    const step = steps.find((s) => s.key === key);
    if (!spec || !step) return;
    const check = contract?.checks.find(
      (c) => c.command && spec.command && normalizeCommand(c.command) === normalizeCommand(spec.command),
    );
    const planTask =
      (check ? plan?.tasks.find((t) => t.id === check.taskId) : undefined) ??
      (spec.key.startsWith('contract-') ? plan?.tasks.find((t) => spec.key.startsWith(`contract-${t.id}-`)) : undefined);
    const files = [...new Set([...(planTask?.files ?? []), ...(check?.files ?? [])])];
    const content = `修复验证失败:${step.label}${spec.command ? `(${spec.command})` : ''}${
      files.length > 0 ? `,涉及 ${files.join('、')}` : ''
    }`;
    setTodoMsg(null);
    try {
      await todoAppend(sessionId, [{ content, priority: 'high' }]);
      setTodoMsg({ key, ok: true, text: '已加入待办' });
    } catch (e) {
      setTodoMsg({ key, ok: false, text: e instanceof Error ? e.message : String(e) });
    }
  };

  const toggle = (key: string) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  };

  const runSelected = async () => {
    if (!root) {
      setError('尚未打开工作区');
      return;
    }
    const queue = runnable.filter((s) => selected.has(s.key));
    if (queue.length === 0) {
      setError('请先勾选要运行的步骤');
      return;
    }
    setError(null);
    const next: Record<string, VerifyRunResult> = {};
    setResults({});
    for (const spec of queue) {
      setRunning(spec.key);
      const r = await runVerifyCommand({ key: spec.key, cwd: root, command: spec.command! });
      next[spec.key] = r;
      setResults({ ...next });
      // 首个失败即停:后续结果没有参考价值,也不该假装跑过
      if (r.status === 'failed') break;
    }
    setRunning(null);
  };

  return (
    <div className="dwb-card">
      <div className="dwb-card-head">
        <span className="dwb-card-title">验证结论</span>
        <span className={`dwb-chip ${CHIP_CLASS[report.overall]}`}>{STATUS_TEXT[report.overall]}</span>
        <span className="sp" />
        <button
          type="button"
          className="btn xs primary"
          disabled={running !== null || runnable.length === 0}
          onClick={() => void runSelected()}
        >
          {running ? `运行中…` : '运行勾选项'}
        </button>
        <button
          type="button"
          className="btn xs"
          disabled={running !== null || Object.keys(results).length === 0}
          onClick={() => {
            setResults({});
            setError(null);
          }}
        >
          清空
        </button>
      </div>

      {/* 没有可跑步骤时只留一行原因,不再叠一句「未运行:没有执行任何步骤」 */}
      {runnable.length > 0 ? (
        <div className={`dwb-verify-summary ${SUMMARY_CLASS[report.overall]}`}>{summary}</div>
      ) : null}
      {error ? (
        <div className="dwb-err" role="alert">
          {error}
        </div>
      ) : null}

      {runnable.length === 0 ? (
        <div className="dwb-muted">
          {!root
            ? '未打开工作区：验证需要项目目录。'
            : profile
              ? '当前项目未发现 typecheck / lint / test / build 脚本。'
              : '正在读取项目画像…'}
        </div>
      ) : (
        <>
          <p className="dwb-muted">勾选要执行的步骤；任一步失败立即停止，避免后续结果掩盖问题。</p>
          <ul className="dwb-verify-steps">
            {steps.map((s, i) => {
              const spec = specs[i];
              const runnableStep = Boolean(spec.command);
              return (
                <li key={s.key} className="dwb-verify-step">
                  <input
                    type="checkbox"
                    checked={selected.has(s.key)}
                    disabled={!runnableStep || running !== null}
                    onChange={() => toggle(s.key)}
                    aria-label={s.label}
                  />
                  <span className="lbl" title={spec.command ?? s.label}>
                    {s.label}
                  </span>
                  {s.duration_ms != null ? (
                    <span className="dwb-muted">{Math.round(s.duration_ms / 100) / 10}s</span>
                  ) : null}
                  <span className={`st ${s.status}`}>
                    {running === s.key ? '运行中…' : STATUS_TEXT[s.status]}
                  </span>
                  {s.status === 'failed' && sessionId ? (
                    <button type="button" className="btn xs" onClick={() => void pushTodo(s.key)}>
                      转待办
                    </button>
                  ) : null}
                </li>
              );
            })}
          </ul>
        </>
      )}

      {/* N3:影响面(最近检查点变更 → 一跳依赖与建议测试) */}
      <ImpactBlock sessionId={sessionId} />

      {todoMsg ? (
        <div className={todoMsg.ok ? 'dwb-ok' : 'dwb-err'} role={todoMsg.ok ? undefined : 'alert'}>
          {todoMsg.text}
        </div>
      ) : null}

      {steps
        .filter((s) => s.detail)
        .slice(0, 1)
        .map((s) => (
          <div key={s.key}>
            <div className="dwb-muted">失败输出</div>
            <pre className="dwb-verify-out">{s.detail}</pre>
          </div>
        ))}
    </div>
  );
}
