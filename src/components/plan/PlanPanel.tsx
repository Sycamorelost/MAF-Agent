//! M4 计划面板 —— 项目画像 + DevPlan 审阅/批准 + 收尾归因 + 变更(§8.1/§8.2)。
//!
//! 页签内三段,自上而下:
//! 1. 项目画像:先理解项目(包管理器/脚本/缺失项),命令不靠猜
//! 2. 计划:任务、依赖顺序、验收标准、实际改动归因
//! 3. 变更:变更集基线 + 备份快照 + Diff + 单文件恢复
//!
//! 明确不显示自由文本"已完成":每步只给实际文件、变更 ID、运行后差异与冲突。

import { useMemo } from 'react';
import { useDevPlanStore } from '../../stores/devPlan';
import { topoSortTasks } from '../../lib/devworkbench/types';
import { ProjectProfileCard } from './ProjectProfileCard';
import { ChangesCard } from './ChangesCard';
import { DesignContractCard } from './DesignContractCard';
import { PlanContractCard } from './PlanContractCard';
import { DesignTokenCard } from './DesignTokenCard';
import { ApiContractCard } from './ApiContractCard';
import { ScaffoldCard } from './ScaffoldCard';
import type { WorkbenchData } from '../inspector/useWorkbenchData';

const PHASE_LABEL: Record<string, string> = {
  draft: '草稿',
  approved: '已批准(已记基线)',
  running: '运行中',
  done: '已收尾',
  failed: '有失败',
};

export function PlanPanel({
  root = null,
  data = null,
  sessionId = null,
}: {
  /** 当前工作区路径(项目画像的扫描根) */
  root?: string | null;
  /** 检查器聚合数据(备份列表、会话 id);为空时变更卡只显示空态 */
  data?: WorkbenchData | null;
  /** C2/C3/C6 需要按会话解析相对路径;为空时不渲染这三张卡 */
  sessionId?: string | null;
}) {
  const {
    plan,
    phase,
    problems,
    changeSet,
    deltas,
    lastRollback,
    error,
    designContract,
    contract,
    approve,
    finalize,
    rollback,
    clear,
  } = useDevPlanStore();

  const ordered = useMemo(() => (plan ? topoSortTasks(plan.tasks).order : []), [plan]);
  const counts = useMemo(() => {
    const by = { planned: 0, running: 0, done: 0, failed: 0, skipped: 0 };
    for (const t of ordered) by[t.status] += 1;
    return by;
  }, [ordered]);

  return (
    <div className="plan-panel">
      <ProjectProfileCard root={root} />
      <DesignContractCard contract={designContract} />
      <PlanContractCard contract={contract} />
      {sessionId ? (
        <>
          <DesignTokenCard sessionId={sessionId} />
          <ApiContractCard sessionId={sessionId} />
          <ScaffoldCard sessionId={sessionId} />
        </>
      ) : null}
      <ChangesCard data={data} />

      {!plan ? (
        <div className="plan-empty">
          暂无计划。让 Agent 在对话中先做只读调查并给出计划,批准后会自动记录文件基线。
        </div>
      ) : (
        <>
          <div className="plan-head">
            <span className="plan-goal" title={plan.goal}>{plan.goal}</span>
            <span className={`plan-phase ${phase}`}>{PHASE_LABEL[phase] ?? phase}</span>
          </div>

          {problems.length > 0 ? (
            <ul className="plan-problems">
              {problems.map((p, i) => (
                <li key={i}>{p}</li>
              ))}
            </ul>
          ) : null}
          {error ? <div className="plan-error" role="alert">{error}</div> : null}

          <div className="plan-actions">
            <button
              type="button"
              className="btn primary xs"
              disabled={phase !== 'draft'}
              onClick={() => void approve()}
            >
              批准并记基线
            </button>
            <button
              type="button"
              className="btn xs"
              disabled={phase !== 'running' && phase !== 'approved'}
              onClick={() => void finalize()}
            >
              收尾并归因
            </button>
            <button
              type="button"
              className="btn xs"
              disabled={!changeSet}
              onClick={() => void rollback()}
            >
              按变更集回滚
            </button>
            <button type="button" className="btn xs" onClick={clear}>
              清除
            </button>
          </div>

          <div className="plan-summary">
            任务 {ordered.length} 个(完成 {counts.done} / 进行 {counts.running} / 待办 {counts.planned})·
            不可触碰 {plan.out_of_scope.length} 项 · 基线文件 {changeSet?.files.length ?? 0} 个
          </div>

          <ol className="plan-tasks">
            {ordered.map((t) => (
              <li key={t.id} className={`plan-task ${t.status}`}>
                <div className="plan-task-head">
                  <span className="plan-task-title">{t.title}</span>
                  <span className="plan-task-state">{t.status}</span>
                </div>
                {t.files.length > 0 ? (
                  <div className="plan-task-files">
                    {t.files.map((f) => (
                      <code key={f} className="plan-file">{f}</code>
                    ))}
                  </div>
                ) : null}
                {t.acceptance.length > 0 ? (
                  <ul className="plan-task-acceptance">
                    {t.acceptance.map((a, i) => (
                      <li key={i}>{a}</li>
                    ))}
                  </ul>
                ) : null}
                {t.depends_on.length > 0 ? (
                  <div className="plan-task-deps">依赖: {t.depends_on.join(', ')}</div>
                ) : null}
                {t.risk ? <div className="plan-task-risk">风险: {t.risk}</div> : null}
                {t.rollback ? <div className="plan-task-rollback">回滚: {t.rollback}</div> : null}
              </li>
            ))}
          </ol>

          {deltas.length > 0 ? (
            <div className="plan-deltas">
              <div className="plan-section-title">实际改动 {deltas.length} 个文件</div>
              <ul>
                {deltas.map((d) => (
                  <li key={d.path} className={d.deleted ? 'deleted' : 'changed'}>
                    <code>{d.path}</code>
                    <span>{d.deleted ? '已删除' : `${d.before.slice(0, 7)} → ${d.after.slice(0, 7)}`}</span>
                  </li>
                ))}
              </ul>
            </div>
          ) : null}

          {lastRollback ? (
            <div className="plan-rollback-result">
              {lastRollback.note
                ? lastRollback.note
                : `已还原 ${lastRollback.restored} 个文件${
                    lastRollback.failed.length ? `,${lastRollback.failed.length} 个失败` : ''
                  }`}
            </div>
          ) : null}
        </>
      )}
    </div>
  );
}
