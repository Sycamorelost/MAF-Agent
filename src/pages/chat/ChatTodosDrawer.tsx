import { useEffect, useRef, useState } from 'react';
import * as ipc from '../../lib/ipc';
import { IconChevronDown, IconRefresh, IconZap } from '../../components/icons';
import type { TodoItem } from '../../lib/ipc/session';
import { ChatTodoRow } from './ChatTodoRow';
import { currentStep, todoProgress } from './chatTodosModel';

/** 任务详情抽屉:非模态区域,与紧凑栏共享表面语言。 */
export function ChatTodosDrawer({
  sessionId,
  todos,
  startedAt,
  changedId,
  now,
  refreshing,
  drawerId,
  onRefresh,
  onClose,
  onPromoted,
}: {
  sessionId: string;
  todos: TodoItem[];
  startedAt: Record<string, number>;
  changedId: string | null;
  now: number;
  refreshing: boolean;
  drawerId: string;
  onRefresh: () => void;
  onClose: () => void;
  /** 提升成功后通知外层(用于 toast / 关闭抽屉)。 */
  onPromoted?: (summary: { lifted: number }) => void;
}) {
  const drawerRef = useRef<HTMLDivElement | null>(null);
  const listRef = useRef<HTMLUListElement | null>(null);
  const [entered, setEntered] = useState(false);
  const [promoting, setPromoting] = useState(false);
  const [promoteError, setPromoteError] = useState<string | null>(null);
  const progress = todoProgress(todos);
  const step = currentStep(todos);

  /** 可提升的 todo:尚未关联目标级任务的条目。 */
  const unlinked = todos.filter((t) => !t.task_id);
  const canPromote = !promoting && unlinked.length > 0;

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

  /** 提升未关联 todo 组为目标级任务:标题取当前第一条的内容截断。 */
  const handlePromote = async () => {
    if (!canPromote) return;
    setPromoting(true);
    setPromoteError(null);
    const ids = unlinked.map((t) => t.id);
    const first = unlinked[0]?.content.trim() ?? '';
    const title = first.slice(0, 40) || '提升自会话清单';
    try {
      await ipc.taskPromoteTodos(sessionId, title, ids);
      onPromoted?.({ lifted: ids.length });
    } catch (e) {
      setPromoteError(e instanceof Error ? e.message : String(e));
    } finally {
      setPromoting(false);
    }
  };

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
          className="chat-todos-promote"
          title="把当前未关联的步骤提升为目标级任务(进任务中心)"
          aria-label="提升为任务"
          disabled={!canPromote}
          onClick={() => void handlePromote()}
        >
          <IconZap size={13} />
          {promoting ? '提升中…' : `提升为任务(${unlinked.length})`}
        </button>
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
      {promoteError && (
        <div className="chat-todos-promote-error" role="alert">
          {promoteError}
        </div>
      )}
    </div>
  );
}
