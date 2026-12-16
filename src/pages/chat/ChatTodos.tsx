//! 会话任务清单条(harness todo 面板):实时展示模型分解的多步任务进度。
//! 数据源:`session_get_todos` 初始拉取 + `session-todos-{id}` 事件快照;
//! 同时监听 `chat-notice-{id}` 把后端通知(如上下文自动压缩)转给对话页横幅。

import { useCallback, useEffect, useId, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import {
  chatNoticeEvent,
  sessionGetTodos,
  todosEvent,
  type TodoItem,
} from '../../lib/ipc/session';
import { useToast } from '../../lib/useToast';
import Toast from '../../components/Toast';
import { useSubagentsStore } from '../../stores/subagents';
import { deriveAutoAdvance } from './chatTodosSubagent';
import { ChatTodosHead } from './ChatTodosHead';
import { ChatTodosDrawer } from './ChatTodosDrawer';
import { currentStep, todoProgress } from './chatTodosModel';

interface Props {
  sessionId: string;
  /** 把后端通知转给对话页已有横幅(compressNotice)展示。 */
  onNotice: (msg: string) => void;
  /** 隐藏清单本体(工作台模式由左栏任务计划展示),但仍保留事件订阅。 */
  hidden?: boolean;
  /** 有待决策主卡时压成一行灰字:底部固定区不出现第二张描边卡片。 */
  compact?: boolean;
}

const CHANGE_HIGHLIGHT_MS = 1200;

export function ChatTodos({ sessionId, onNotice, hidden = false, compact = false }: Props) {
  const [todos, setTodos] = useState<TodoItem[]>([]);
  // 默认收起:与输入框同高的紧凑横条,点击展开看详细列表
  const [expanded, setExpanded] = useState(false);
  // 手动刷新进行中:禁用按钮并以文字反馈,失败用 toast 明示,不静默吞错
  const [refreshing, setRefreshing] = useState(false);
  // 状态刚变化的行:短暂高亮,便于用户看到「哪一步推进了」
  const [changedId, setChangedId] = useState<string | null>(null);
  // 计时 tick:存在进行中任务时每秒刷新一次当前步骤耗时
  const [, setTick] = useState(0);
  const { toast, showToast, hideToast } = useToast();

  const todosRef = useRef<TodoItem[]>([]);
  const startedRef = useRef<Record<string, number>>({});
  const changedTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const headRef = useRef<HTMLButtonElement | null>(null);
  const drawerId = useId();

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

  const openDrawer = () => setExpanded(true);
  /** 收起后把焦点还给触发头,键盘用户不会掉到页面开头。 */
  const closeDrawer = () => {
    setExpanded(false);
    headRef.current?.focus();
  };

  // session 切换:清列表 + 重新拉取 + 订阅事件
  useEffect(() => {
    let alive = true;
    todosRef.current = [];
    startedRef.current = {};
    setTodos([]);
    setExpanded(false);
    const safeRefresh = () =>
      sessionGetTodos(sessionId)
        .then((v) => alive && applyTodos(v))
        .catch(() => {});
    void safeRefresh();
    // 事件带清单快照:直接应用,省掉一次 DB 查询;payload 非法时才回退拉取
    const unTodo = listen<TodoItem[]>(todosEvent(sessionId), (e) => {
      if (!alive) return;
      if (Array.isArray(e.payload)) applyTodos(e.payload);
      else void safeRefresh();
    });
    const unNotice = listen<string>(chatNoticeEvent(sessionId), (e) => {
      if (!alive) return;
      onNotice(e.payload);
    });
    return () => {
      alive = false;
      void unTodo.then((f) => f());
      void unNotice.then((f) => f());
    };
  }, [sessionId, onNotice, applyTodos]);

  // 抽屉展开时主动刷新一次(双保险,避免事件漏推/竞态)
  useEffect(() => {
    if (!expanded) return;
    void sessionGetTodos(sessionId)
      .then((v) => applyTodos(v))
      .catch(() => {});
  }, [expanded, sessionId, applyTodos]);

  // 手动刷新:带非颜色反馈与结果提示,让用户确认「确实重新拉了一次」
  const handleManualRefresh = () => {
    if (refreshing) return;
    setRefreshing(true);
    sessionGetTodos(sessionId)
      .then((v) => {
        const unchanged = JSON.stringify(v) === JSON.stringify(todosRef.current);
        applyTodos(v);
        if (unchanged) showToast('已是最新进度');
      })
      .catch(() => showToast('任务进度刷新失败,请检查连接后重试'))
      .finally(() => setRefreshing(false));
  };

  const inProgressId = currentStep(todos)?.id;

  // 订阅当前会话子代理快照:终态子代理触发绑定 todo 自动推进(派生,不改 db)。
  // 注意:selector 必须返回引用稳定的值,否则 zustand 浅比较判定每次都"变了"→ 死循环。
  // 故订阅整个 bySession map(引用只在 store 更新时变),values 在组件体内按 sessionId 取。
  const bySession = useSubagentsStore((s) => s.bySession);
  const subagents = Object.values(bySession[sessionId] ?? {});
  const displayTodos = deriveAutoAdvance(todos, subagents);

  // 有进行中任务时每秒刷新耗时;没有则不跑定时器
  useEffect(() => {
    if (!inProgressId) return;
    const timer = setInterval(() => setTick((n) => n + 1), 1000);
    return () => clearInterval(timer);
  }, [inProgressId]);

  useEffect(
    () => () => {
      if (changedTimer.current) clearTimeout(changedTimer.current);
    },
    [],
  );

  if (hidden || displayTodos.length === 0) return null;
  const now = Date.now();

  // 有待决策时只保留一行状态:说明还有任务在跑,点击仍可展开抽屉。
  if (compact && !expanded) {
    const progress = todoProgress(displayTodos);
    const step = currentStep(displayTodos);
    const active = progress.total - progress.done;
    return (
      <div className="chat-todos is-compact">
        <button type="button" className="chat-todos-compact" onClick={openDrawer}>
          <span>同时有 {active} 项任务进行中</span>
          {step && <span className="chat-todos-compact-step">{step.content}</span>}
        </button>
        {toast && <Toast text={toast} onClose={hideToast} />}
      </div>
    );
  }

  return (
    <div className="chat-todos">
      <ChatTodosHead
        todos={displayTodos}
        expanded={expanded}
        controls={drawerId}
        headRef={headRef}
        startedAt={startedRef.current}
        now={now}
        onToggle={() => (expanded ? closeDrawer() : openDrawer())}
      />
      {expanded && (
        <ChatTodosDrawer
          drawerId={drawerId}
          sessionId={sessionId}
          todos={displayTodos}
          startedAt={startedRef.current}
          changedId={changedId}
          now={now}
          refreshing={refreshing}
          onRefresh={handleManualRefresh}
          onClose={closeDrawer}
          onPromoted={({ lifted }) =>
            showToast(lifted > 0 ? `已提升 ${lifted} 条为目标级任务` : '已同步任务关联')
          }
        />
      )}
      {toast && <Toast text={toast} onClose={hideToast} />}
    </div>
  );
}
