import type { BoardTask, TaskPatch } from '../../lib/ipc';
import { IconCheck, IconClock, IconPlay, IconStop } from '../icons';
import {
  BLOCK_LABEL,
  PHASE_LABEL,
  STATUS_LABEL,
  bucketOf,
  deadlineLabel,
  isOverdue,
} from './taskModel';

/** 单张任务卡片:阶段/状态操作由外层装配,卡片只做展示与点击分发。 */
export function TaskCard({
  task,
  busy,
  highlighted = false,
  onOpen,
  onPatch,
}: {
  task: BoardTask;
  busy: boolean;
  /** 全局搜索命中时高亮(来自 ?task= 参数) */
  highlighted?: boolean;
  onOpen: () => void;
  onPatch: (patch: TaskPatch) => void;
}) {
  const finished = task.status === 'done' || task.status === 'failed';
  const bucket = bucketOf(task);
  const overdue = isOverdue(task.deadline);
  const pct = task.steps_total > 0 ? Math.round((task.steps_done / task.steps_total) * 100) : 0;
  // 空标题(脏数据)也要有可点击的一行文字,否则卡片只剩目标文本
  const title = task.title.trim() || '未命名任务';
  // 解析失败的截止时间不给空标签,避免只剩一个时钟图标
  const deadline = deadlineLabel(task.deadline);

  return (
    <article className={`tc-card is-${bucket}${highlighted ? ' is-highlighted' : ''}`}>
      <div className="tc-card-head">
        <button
          type="button"
          className="tc-card-title"
          title={`打开对话:${task.session_title}`}
          onClick={onOpen}
        >
          {title}
        </button>
        <span className={`tc-pri ${task.priority}`} title="优先级">
          {task.priority === 'high' ? '高' : task.priority === 'low' ? '低' : '中'}
        </span>
      </div>
      {task.goal && (
        <p className="tc-card-goal" title={task.goal}>
          {task.goal}
        </p>
      )}
      <div className="tc-card-meta">
        <span className={`tc-status ${task.status}`}>{STATUS_LABEL[task.status] ?? task.status}</span>
        {task.phase && <span className="tc-tag phase">{PHASE_LABEL[task.phase] ?? task.phase}</span>}
        {task.blocked && (
          <span className="tc-tag blocked">{BLOCK_LABEL[task.blocked] ?? task.blocked}</span>
        )}
        {deadline && (
          <span className={`tc-tag${overdue ? ' overdue' : ''}`}>
            <IconClock size={12} />
            {deadline}
          </span>
        )}
      </div>
      {task.steps_total > 0 && (
        <div className="tc-steps" title={`步骤 ${task.steps_done}/${task.steps_total}`}>
          <span className="tc-steps-label">
            步骤 {task.steps_done}/{task.steps_total}
          </span>
          <span
            className="tc-bar"
            role="progressbar"
            aria-label="任务步骤进度"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={pct}
          >
            <span style={{ width: `${pct}%` }} />
          </span>
        </div>
      )}
      {!finished && (
        <div className="tc-card-actions">
          <div className="tc-phase" role="group" aria-label="任务阶段">
            {(['planning', 'executing', 'verifying'] as const).map((p) => (
              <button
                key={p}
                type="button"
                className={`tc-mini${task.phase === p ? ' active' : ''}`}
                disabled={busy}
                title={
                  p === 'planning'
                    ? '规划阶段:只读,禁止写入与执行'
                    : p === 'executing'
                      ? '执行阶段:全量工具'
                      : '验证阶段:只读 + 测试命令'
                }
                onClick={() => onPatch({ phase: task.phase === p ? '' : p })}
              >
                {PHASE_LABEL[p]}
              </button>
            ))}
          </div>
          <div className="tc-status-actions">
            {task.status !== 'running' && (
              <button
                type="button"
                className="tc-mini"
                disabled={busy}
                title="标记为进行中"
                onClick={() => onPatch({ status: 'running' })}
              >
                <IconPlay size={12} />
                开始
              </button>
            )}
            {task.status === 'running' && (
              <button
                type="button"
                className="tc-mini"
                disabled={busy}
                title="暂停"
                onClick={() => onPatch({ status: 'paused' })}
              >
                <IconStop size={12} />
                暂停
              </button>
            )}
            <button
              type="button"
              className="tc-mini ok"
              disabled={busy}
              title="标记完成"
              onClick={() => onPatch({ status: 'done', phase: '' })}
            >
              <IconCheck size={12} />
              完成
            </button>
          </div>
        </div>
      )}
    </article>
  );
}
