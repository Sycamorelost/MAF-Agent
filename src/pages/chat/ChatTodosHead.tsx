import type { RefObject } from 'react';
import { IconChevronDown, IconChevronRight } from '../../components/icons';
import type { TodoItem } from '../../lib/ipc/session';
import { currentStep, elapsedLabel, summaryText, todoProgress } from './chatTodosModel';
import { TodoStatusIcon } from './chatTodoIcons';

/** 紧凑触发头:任务名、完成数、真实进度条、当前步骤与耗时。 */
export function ChatTodosHead({
  todos,
  expanded,
  controls,
  headRef,
  startedAt,
  now,
  onToggle,
}: {
  todos: TodoItem[];
  expanded: boolean;
  controls: string;
  headRef: RefObject<HTMLButtonElement | null>;
  startedAt: Record<string, number>;
  now: number;
  onToggle: () => void;
}) {
  const progress = todoProgress(todos);
  const step = currentStep(todos);
  const allDone = progress.total > 0 && progress.done === progress.total;
  const status = step?.status ?? (allDone ? 'completed' : 'pending');
  const statusText = allDone ? '已完成' : step ? '进行中' : '待执行';
  const started = step ? startedAt[step.id] : undefined;
  return (
    <button
      type="button"
      ref={headRef}
      className="chat-todos-head"
      aria-expanded={expanded}
      aria-controls={controls}
      onClick={onToggle}
    >
      <span className="chat-todos-title">任务</span>
      <span className="chat-todos-count">
        {progress.done}/{progress.total}
      </span>
      <span
        className="chat-todos-progress"
        role="progressbar"
        aria-label={`任务完成 ${progress.percent}%`}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={progress.percent}
      >
        <i style={{ width: `${progress.percent}%` }} />
      </span>
      <span className="chat-todos-summary">
        <span className="chat-todos-summary-status">
          <TodoStatusIcon status={status} size={12} />
          <span className="chat-todos-status-text">{statusText}</span>
        </span>
        <span className="chat-todos-summary-text">{summaryText(todos, progress, step)}</span>
        {started !== undefined && <span className="chat-todo-elapsed">{elapsedLabel(started, now)}</span>}
      </span>
      {expanded ? <IconChevronDown size={14} /> : <IconChevronRight size={14} />}
    </button>
  );
}
