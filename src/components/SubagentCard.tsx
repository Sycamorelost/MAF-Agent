//! 时间线中的子代理块:默认单行,展开查看动作、过程、回执或持久化结果。

import { useState } from 'react';
import { IconCheck, IconChevronDown, IconChevronRight, IconX } from './icons';
import { delegateTaskOf, fmtMs, parseDelegate, type Trace } from '../lib/toolTrace';
import type { SubagentTask } from '../stores/subagents';

const ROLE_LABELS: Record<string, string> = {
  explorer: '探索',
  worker: '执行',
  reviewer: '审查',
  planner: '计划',
  researcher: '检索',
  writer: '撰写',
  devops: '运维',
};

const STATUS_LABELS: Record<SubagentTask['status'], string> = {
  queued: '等待调度',
  running: '执行中',
  waiting: '等待写入',
  completed: '已完成',
  partial: '部分完成',
  failed: '失败',
  cancelled: '已取消',
};

function TaskStatusIcon({ status }: { status: SubagentTask['status'] }) {
  if (status === 'completed' || status === 'partial') {
    return <span className="subagent-ic is-ok"><IconCheck size={11} /></span>;
  }
  if (status === 'failed' || status === 'cancelled') {
    return <span className="subagent-ic is-err"><IconX size={11} /></span>;
  }
  return <span className="subagent-ic is-active" aria-label={STATUS_LABELS[status]} />;
}

export function SubagentCard({
  trace = null,
  task = null,
}: {
  trace?: Trace | null;
  task?: SubagentTask | null;
}) {
  const [open, setOpen] = useState(false);
  if (!trace && !task) return null;

  const parsed = trace ? parseDelegate(trace) : { agent: '', summary: '' };
  const title = task?.title || parsed.agent || delegateTaskOf(trace?.args ?? null) || '子任务';
  const status = task?.status ?? (trace?.ok === false ? 'failed' : 'completed');
  const statusLabel = STATUS_LABELS[status];
  const role = task ? (ROLE_LABELS[task.role] ?? task.role) : '子代理';
  const elapsed = fmtMs(task?.elapsed_ms ?? trace?.elapsedMs ?? null);
  const action = task?.current_action?.trim();
  const history = task?.history ?? [];
  const receipt = task?.receipt ?? null;
  // 有任务快照时以结构化回执为准;只有无法还原的旧记录才展示原始文本。
  const resultText = !task && trace
    ? parsed.summary || (trace.ok ? '子任务执行完成' : '子任务执行失败')
    : '';
  const hasDetail = !!(action || history.length || receipt || resultText);

  return (
    <section className="subagent-tree subagent-card" aria-label={`子代理:${title}`}>
      <div className={`subagent-row subagent-${status}`}>
        <div
          className="subagent-main"
          style={{ marginLeft: `${Math.max(0, (task?.depth ?? 1) - 1) * 14}px` }}
        >
          <TaskStatusIcon status={status} />
          <span className="subagent-title" title={`${role} · ${title} · ${statusLabel}`}>
            子代理 · {title}
          </span>
          <span className="subagent-status">{statusLabel}</span>
          {hasDetail && (
            <button
              type="button"
              className="subagent-toggle"
              title="过程与回执"
              aria-label={`${open ? '收起' : '展开'}子代理过程与回执`}
              aria-expanded={open}
              onClick={() => setOpen((value) => !value)}
            >
              {open ? <IconChevronDown size={12} /> : <IconChevronRight size={12} />}
            </button>
          )}
        </div>
        {open && (
          <div className="subagent-details">
            <p className="subagent-detail-meta">
              {role} · {statusLabel}{elapsed && ` · ${elapsed}`}
            </p>
            {action && <p className="subagent-detail-action">{action}</p>}
            {history.length > 0 && (
              <ol className="subagent-history">
                {history.map((item, index) => <li key={`${index}-${item}`}>{item}</li>)}
              </ol>
            )}
            {receipt && (
              <div className="subagent-receipt">
                <p>{receipt.summary}</p>
                {receipt.tests && <p>验证:{receipt.tests}</p>}
                {receipt.files.length > 0 && <p>改动:{receipt.files.join('、')}</p>}
                {receipt.artifacts.length > 0 && <p>产物:{receipt.artifacts.join('、')}</p>}
                {receipt.issues.length > 0 && (
                  <ul>{receipt.issues.map((issue) => <li key={issue}>{issue}</li>)}</ul>
                )}
              </div>
            )}
            {resultText && <div className="subagent-receipt"><p>{resultText}</p></div>}
          </div>
        )}
      </div>
    </section>
  );
}
