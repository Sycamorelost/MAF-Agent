//! 会话任务清单条(harness todo 面板):实时展示模型分解的多步任务进度。
//! 数据源:`session_get_todos` 初始拉取 + `session-todos-{id}` 事件快照;
//! 同时监听 `chat-notice-{id}` 把后端通知(如上下文自动压缩)转给对话页横幅。

import { useCallback, useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import {
  chatNoticeEvent,
  sessionGetTodos,
  todosEvent,
  type TodoItem,
} from '../../lib/ipc/session';
import { IconChevronDown, IconChevronRight, IconRefresh } from '../../components/icons';
import { useToast } from '../../lib/useToast';
import Toast from '../../components/Toast';

interface Props {
  sessionId: string;
  /** 把后端通知转给对话页已有横幅(compressNotice)展示。 */
  onNotice: (msg: string) => void;
  /** 隐藏清单本体(工作台模式由左栏任务计划展示),但仍保留事件订阅。 */
  hidden?: boolean;
}

const CHANGE_HIGHLIGHT_MS = 1200;

function elapsedLabel(from: number, now: number): string {
  const sec = Math.max(0, Math.floor((now - from) / 1000));
  const m = Math.floor(sec / 60);
  const s = sec % 60;
  return `${m}:${String(s).padStart(2, '0')}`;
}

export function ChatTodos({ sessionId, onNotice, hidden = false }: Props) {
  const [todos, setTodos] = useState<TodoItem[]>([]);
  // 默认收起:与输入框同高的紧凑横条,点击展开看详细列表
  const [collapsed, setCollapsed] = useState(true);
  // 反向动画过渡态:点击收起后先播放 reverse,播完再真正卸载
  const [closing, setClosing] = useState(false);
  // 手动刷新进行中(图标旋转反馈);失败用 toast 明示,不再静默吞错
  const [refreshing, setRefreshing] = useState(false);
  // 状态刚变化的行:短暂高亮,便于用户看到「哪一步推进了」
  const [changedId, setChangedId] = useState<string | null>(null);
  // 计时 tick:存在进行中任务时每秒刷新一次当前步骤耗时
  const [, setTick] = useState(0);
  const { toast, showToast, hideToast } = useToast();

  const todosRef = useRef<TodoItem[]>([]);
  const startedRef = useRef<Record<string, number>>({});
  const changedTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const listRef = useRef<HTMLUListElement | null>(null);
  const drawerRef = useRef<HTMLDivElement | null>(null);

  const DRAWER_ANIM_MS = 180;

  /** 应用一份清单快照:记录状态变更高亮与各步骤开始时间。 */
  const applyTodos = useCallback((next: TodoItem[]) => {
    const prevStatus = new Map(todosRef.current.map((t) => [t.id, t.status]));
    next.forEach((t) => {
      if (t.status === 'in_progress' && startedRef.current[t.id] === undefined) {
        startedRef.current[t.id] = Date.now();
      }
      if (t.status === 'completed' || t.status === 'cancelled') {
        delete startedRef.current[t.id];
      }
    });
    const changed = next.find((t) => prevStatus.get(t.id) !== t.status);
    todosRef.current = next;
    setTodos(next);
    if (changed) {
      setChangedId(changed.id);
      if (changedTimer.current) clearTimeout(changedTimer.current);
      changedTimer.current = setTimeout(() => setChangedId(null), CHANGE_HIGHLIGHT_MS);
    }
  }, []);

  const openDrawer = () => {
    setClosing(false);
    setCollapsed(false);
  };
  const closeDrawer = () => {
    if (collapsed) return;
    setClosing(true);
    window.setTimeout(() => {
      setCollapsed(true);
      setClosing(false);
    }, DRAWER_ANIM_MS);
  };

  const refresh = useCallback(
    () =>
      sessionGetTodos(sessionId)
        .then((v) => applyTodos(v))
        .catch(() => {}),
    [sessionId, applyTodos],
  );

  // 手动刷新:带旋转反馈与结果提示,让用户确认「确实重新拉了一次」
  const handleManualRefresh = () => {
    if (refreshing) return;
    setRefreshing(true);
    sessionGetTodos(sessionId)
      .then((v) => {
        const unchanged = JSON.stringify(v) === JSON.stringify(todos);
        applyTodos(v);
        if (unchanged) showToast('已是最新进度');
      })
      .catch(() => showToast('任务进度刷新失败,请稍后重试'))
      .finally(() => setRefreshing(false));
  };

  // session 切换:清列表 + 重新拉取 + 订阅事件
  useEffect(() => {
    let alive = true;
    todosRef.current = [];
    startedRef.current = {};
    setTodos([]);
    const safeRefresh = () =>
      sessionGetTodos(sessionId)
        .then((v) => alive && applyTodos(v))
        .catch(() => {});
    void safeRefresh();
    // 事件带清单快照:直接应用,省掉一次 DB 查询;payload 非法时才回退拉取
    const unTodo = listen<TodoItem[]>(todosEvent(sessionId), (e) => {
      if (Array.isArray(e.payload)) applyTodos(e.payload);
      else void safeRefresh();
    });
    const unNotice = listen<string>(chatNoticeEvent(sessionId), (e) => onNotice(e.payload));
    return () => {
      alive = false;
      void unTodo.then((f) => f());
      void unNotice.then((f) => f());
    };
  }, [sessionId, onNotice, applyTodos]);

  // 抽屉展开时主动刷新一次(双保险,避免事件漏推/竞态)
  useEffect(() => {
    if (!collapsed) void refresh();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [collapsed]);

  const inProgress = todos.find((t) => t.status === 'in_progress');
  const inProgressId = inProgress?.id;

  // 有进行中任务时每秒刷新耗时;没有则不跑定时器
  useEffect(() => {
    if (!inProgressId) return;
    const timer = setInterval(() => setTick((n) => n + 1), 1000);
    return () => clearInterval(timer);
  }, [inProgressId]);

  // 抽屉展开时自动滚到当前步骤,长清单也不用手动找
  useEffect(() => {
    if (collapsed || !inProgressId) return;
    const el = listRef.current?.querySelector<HTMLElement>(
      `[data-todo-id="${CSS.escape(inProgressId)}"]`,
    );
    el?.scrollIntoView({ block: 'nearest' });
  }, [collapsed, inProgressId]);

  useEffect(
    () => () => {
      if (changedTimer.current) clearTimeout(changedTimer.current);
    },
    [],
  );

  // 抽屉高度按「可用空间」收敛:小窗只有 420px 高,清单顶到窗口外会被裁成半截。
  // 这里把抽屉压到「抽屉底 → 窗口顶」之间的高度,超出部分交给列表自己滚动。
  useEffect(() => {
    const el = drawerRef.current;
    if (!el) return;
    const fit = () => {
      // 抽屉底 = 紧凑头(父元素)顶 - 6px 间隙;顶部再留 8px 边距
      const anchor = el.parentElement?.getBoundingClientRect().top ?? 0;
      el.style.maxHeight = `${Math.max(140, Math.round(anchor - 14))}px`;
    };
    fit();
    // 输入框长高、窗口缩放都会挪动紧凑头,低频跟随即可,避免逐帧测量
    const timer = setInterval(fit, 300);
    window.addEventListener('resize', fit);
    return () => {
      clearInterval(timer);
      window.removeEventListener('resize', fit);
      el.style.maxHeight = '';
    };
  }, [collapsed, closing, todos.length]);

  if (hidden || todos.length === 0) return null;
  const done = todos.filter((t) => t.status === 'completed').length;
  const total = todos.length;
  const percent = total > 0 ? Math.round((done / total) * 100) : 0;
  const pendingCount = todos.filter((t) => t.status === 'pending').length;
  const cancelledCount = todos.filter((t) => t.status === 'cancelled').length;
  const now = Date.now();
  // 单行摘要:进行中任务 or 全部完成 or 下一个待办 or 第一条
  const summary = inProgress
    ? inProgress.content
    : done === total
      ? '全部任务已完成'
      : todos.find((t) => t.status === 'pending')?.content ?? todos[0]?.content ?? '';

  const statusLabel: Record<string, string> = {
    pending: '待执行',
    in_progress: '执行中',
    completed: '已完成',
    cancelled: '已取消',
  };
  const priorityLabel: Record<string, string> = { high: '高优先', medium: '中优先', low: '低优先' };

  return (
    <div className={`chat-todos${collapsed ? '' : ' is-open'}`}>
      {/* 紧凑触发头:点击展开/收起 */}
      <button
        type="button"
        className="chat-todos-head"
        onClick={() => (collapsed ? openDrawer() : closeDrawer())}
      >
        <span className="chat-todos-title">任务</span>
        <span className="chat-todos-count">
          {done}/{total}
        </span>
        <span
          className="chat-todos-progress"
          role="progressbar"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={percent}
          title={`完成 ${percent}%`}
        >
          <i style={{ width: `${percent}%` }} />
        </span>
        <span className="chat-todos-summary" title={summary}>
          {done === total ? (
            <span className="done-text">✓ 全部已完成({done})</span>
          ) : inProgress ? (
            <>
              <span className="dot-sep">·</span>
              <span className="summary-label is-ongoing">进行中</span>
              {summary}
              {startedRef.current[inProgress.id] !== undefined && (
                <span className="chat-todo-elapsed">
                  {elapsedLabel(startedRef.current[inProgress.id], now)}
                </span>
              )}
            </>
          ) : (
            <>
              <span className="dot-sep">·</span>
              {summary}
            </>
          )}
        </span>
        {collapsed ? <IconChevronRight size={14} /> : <IconChevronDown size={14} />}
      </button>
      {/* 抽屉面板:closing 态也要渲染以播放反向动画 */}
      {(!collapsed || closing) && (
        <div ref={drawerRef} className={`chat-todos-drawer${closing ? ' is-closing' : ''}`} role="dialog">
          <div className="chat-todos-drawer-head">
            <div className="chat-todos-drawer-head-main">
              <span className="chat-todos-title">任务详情</span>
              <span className="chat-todos-count">
                {done}/{total}
              </span>
              {pendingCount > 0 && (
                <span className="todo-stat is-pending" title={`${pendingCount} 项待执行`}>
                  待 {pendingCount}
                </span>
              )}
              {cancelledCount > 0 && (
                <span className="todo-stat is-cancelled" title={`${cancelledCount} 项已取消`}>
                  取 {cancelledCount}
                </span>
              )}
            </div>
            <button
              type="button"
              className="chat-todos-refresh"
              title="刷新任务清单"
              disabled={refreshing}
              onClick={(e) => {
                e.stopPropagation();
                handleManualRefresh();
              }}
            >
              <IconRefresh size={14} className={refreshing ? 'spin' : undefined} />
            </button>
            <button
              type="button"
              className="chat-todos-close"
              title="收起"
              onClick={() => closeDrawer()}
            >
              <IconChevronDown size={14} />
            </button>
          </div>
          <ul className="chat-todos-list" ref={listRef}>
            {todos.map((t) => {
              const started = startedRef.current[t.id];
              return (
                <li
                  key={t.id}
                  data-todo-id={t.id}
                  className={`chat-todo is-${t.status}${
                    changedId === t.id ? ' is-changed' : ''
                  }`}
                  title={[
                    `状态:${statusLabel[t.status] ?? t.status}`,
                    `优先级:${priorityLabel[t.priority] ?? t.priority}`,
                    t.task_id ? `关联目标:${t.task_id}` : '',
                  ]
                    .filter(Boolean)
                    .join(' | ')}
                >
                  <i className={`todo-dot is-${t.status}`} />
                  <span className="chat-todo-text">{t.content}</span>
                  {t.status === 'in_progress' && started !== undefined && (
                    <span className="chat-todo-elapsed">{elapsedLabel(started, now)}</span>
                  )}
                  <span className="chat-todo-status">{statusLabel[t.status] ?? t.status}</span>
                  {t.priority === 'high' && t.status !== 'completed' && (
                    <span className="chat-todo-prio">高</span>
                  )}
                </li>
              );
            })}
          </ul>
        </div>
      )}
      {toast && <Toast text={toast} onClose={hideToast} />}
    </div>
  );
}
