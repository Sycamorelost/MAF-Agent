import type { TodoItem } from '../../lib/ipc/session';
import { PRIORITY_LABELS, STATUS_LABELS, elapsedLabel } from './chatTodosModel';
import { TodoStatusIcon } from './chatTodoIcons';

export function ChatTodoRow({
  todo,
  startedAt,
  now,
  changed,
}: {
  todo: TodoItem;
  startedAt?: number;
  now: number;
  changed: boolean;
}) {
  const statusLabel = STATUS_LABELS[todo.status] ?? todo.status;
  const priorityLabel = PRIORITY_LABELS[todo.priority] ?? todo.priority;
  const isCurrent = todo.status === 'in_progress';
  return (
    <li
      data-todo-id={todo.id}
      className={`chat-todo is-${todo.status}${changed ? ' is-changed' : ''}`}
      aria-current={isCurrent ? 'step' : undefined}
    >
      <span className={`chat-todo-status is-${todo.status}`}>
        <TodoStatusIcon status={todo.status} />
        {statusLabel}
      </span>
      <span className="chat-todo-text">{todo.content}</span>
      {isCurrent && startedAt !== undefined && (
        <span className="chat-todo-elapsed">{elapsedLabel(startedAt, now)}</span>
      )}
      <span className={`chat-todo-prio is-${todo.priority}`}>{priorityLabel}</span>
    </li>
  );
}
