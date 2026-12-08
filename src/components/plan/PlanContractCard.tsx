//! C1 计划契约卡(计划页)—— 每条验收标准落到「命令 / 文件 / 人工」。
//!
//! 只读展示:契约由计划文本推导,不提供第二套编辑入口;
//! 批准后命令检查会出现在验证卡里,验收才真正可执行。

import type { ContractCheckKind, PlanContract } from '../../lib/devworkbench/planContract';

const KIND_LABEL: Record<ContractCheckKind, string> = {
  command: '命令',
  file: '文件',
  manual: '人工',
};

export function PlanContractCard({ contract }: { contract: PlanContract | null }) {
  if (!contract || contract.checks.length === 0) return null;
  const pct = Math.round(contract.coverage * 100);
  const shown = contract.checks.slice(0, 20);
  return (
    <div className="dwb-card">
      <div className="dwb-card-head">
        <span className="dwb-card-title">计划契约</span>
        <span className={`dwb-chip ${contract.manual > 0 ? 'warn' : 'ok'}`}>{pct}% 可执行</span>
        <span className="sp" />
        <span className="dwb-muted">
          可执行 {contract.executable} · 人工 {contract.manual}
        </span>
      </div>
      <ul className="plan-contract-list">
        {shown.map((c, i) => (
          <li key={`${c.taskId}-${i}`} className={`plan-contract-row ${c.kind}`}>
            <span className="plan-contract-task">{c.taskId}</span>
            <span className="plan-contract-text" title={c.acceptance}>
              {c.acceptance}
            </span>
            <span className="plan-contract-kind">{KIND_LABEL[c.kind]}</span>
            {c.command ? (
              <code className="plan-file" title={c.command}>
                {c.command}
              </code>
            ) : c.files.length > 0 ? (
              <code className="plan-file" title={c.files.join('\n')}>
                {c.files[0]}
              </code>
            ) : null}
          </li>
        ))}
      </ul>
      {contract.checks.length > shown.length ? (
        <div className="dwb-muted">其余 {contract.checks.length - shown.length} 条未展开</div>
      ) : null}
    </div>
  );
}
