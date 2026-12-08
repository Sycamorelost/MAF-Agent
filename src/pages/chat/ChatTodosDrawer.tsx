import { useEffect, useRef, useState } from 'react';
import { IconChevronDown, IconRefresh } from '../../components/icons';
import type { TodoItem } from '../../lib/ipc/session';
import { ChatTodoRow } from './ChatTodoRow';
import { currentStep, todoProgress } from './chatTodosModel';

/** 任务详情抽屉:非模态区域,与紧凑栏共享表面语言。 */
export function ChatTodosDrawer({
  todos,
  startedAt,
  changedId,
  now,
  refreshing,
  drawerId,
  onRefresh,
  onClose,
}: {
  todos: TodoItem[];
  startedAt: Record<string, number>;
  changedId: string | null;
  now: number;
  refreshing: boolean;
  drawerId: string;
  onRefresh: () => void;
  onClose: () => void;
}) {
  const drawerRef = useRef<HTMLDivElement | null>(null);
  const listRef = useRef<HTMLUListElement | null>(null);
  const [entered, setEntered] = useState(false);
  const progress = todoProgress(todos);
  const step = currentStep(todos);

  // 入场过渡:下一帧再加 is-open,减少动效时由 CSS 直接静止。
  useEffect(() => {
    const raf = requestAnimationFrame(() => setEntered(true));
    return () => cancelAnimationFrame(raf);
  }, []);

  // 高度按「可用空间」收敛:观察紧凑头锚点与窗口尺寸,替代 300ms 轮询测量。
  useEffect(() => {
    const el = drawerRef.current;
    const anchor = el?.parentElement;
    if (!el || !anchor) return;
    const fit = () => {
      const top = anchor.getBoundingClientRect().top;
      el.style.maxHeight = `${Math.max(140, Math.round(top - 14))}px`;
    };
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(anchor);
    window.addEventListener('resize', fit);
    return () => {
      observer.disconnect();
      window.removeEventListener('resize', fit);
      el.style.maxHeight = '';
    };
  }, []);

  // Esc 收起:监听窗口按键,抽屉内任意控件获得焦点时都能退出。
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') closeRef.current();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  // 打开时定位当前步骤,block: nearest 不带动整个聊天容器滚动。
  const stepId = step?.id;
  useEffect(() => {
    if (!stepId) return;
    const el = listRef.current?.querySelector<HTMLElement>(`[data-todo-id="${CSS.escape(stepId)}"]`);
    el?.scrollIntoView({ block: 'nearest' });
  }, [stepId]);

  return (
    <div
      ref={drawerRef}
      id={drawerId}
      className={`chat-todos-drawer${entered ? ' is-open' : ''}`}
      role="region"
      aria-label="任务详情"
    >
      <div className="chat-todos-drawer-head">
        <span className="chat-todos-title">任务详情</span>
        <span className="chat-todos-count">
          {progress.done}/{progress.total}
        </span>
        {progress.pending > 0 && <span className="todo-stat is-pending">待 {progress.pending}</span>}
        {progress.cancelled > 0 && <span className="todo-stat is-cancelled">取消 {progress.cancelled}</span>}
        {refreshing && (
          <span className="chat-todos-refreshing" role="status">
            刷新中
          </span>
        )}
        <span className="chat-todos-drawer-spacer" />
        <button
          type="button"
          className="chat-todos-refresh"
          title="刷新任务清单"
          aria-label="刷新任务清单"
          disabled={refreshing}
          onClick={onRefresh}
        >
          <IconRefresh size={14} />
        </button>
        <button
          type="button"
          className="chat-todos-close"
          title="收起"
          aria-label="收起任务详情"
          onClick={onClose}
        >
          <IconChevronDown size={14} />
        </button>
      </div>
      <ul className="chat-todos-list" ref={listRef}>
        {todos.map((todo) => (
          <ChatTodoRow
            key={todo.id}
            todo={todo}
            startedAt={startedAt[todo.id]}
            now={now}
            changed={changedId === todo.id}
          />
        ))}
      </ul>
    </div>
  );
}
