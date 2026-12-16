// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { TodoItem } from '../../lib/ipc/session';
import { ChatTodos } from './ChatTodos';

const getTodos = vi.hoisted(() => vi.fn());
const listen = vi.hoisted(() => vi.fn());

vi.mock('@tauri-apps/api/event', () => ({ listen }));
vi.mock('../../lib/ipc/session', () => ({
  sessionGetTodos: getTodos,
  todosEvent: (sessionId: string) => `session-todos-${sessionId}`,
  chatNoticeEvent: (sessionId: string) => `chat-notice-${sessionId}`,
}));
vi.mock('../../stores/subagents', () => ({
  useSubagentsStore: ((selector: (s: { bySession: Record<string, unknown> }) => unknown) =>
    selector({ bySession: {} })) as never,
}));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

type Handler = (event: { payload: unknown }) => void;
const handlers = new Map<string, Handler>();
let container: HTMLDivElement;
let root: Root;
let mounted = false;
let onNotice: ReturnType<typeof vi.fn>;
let scrollIntoView: ReturnType<typeof vi.fn>;

class ResizeObserverMock {
  static instances: ResizeObserverMock[] = [];
  observed: Element[] = [];
  disconnected = false;
  constructor(_callback: ResizeObserverCallback) {
    ResizeObserverMock.instances.push(this);
  }
  observe(target: Element) {
    this.observed.push(target);
  }
  unobserve(target: Element) {
    this.observed = this.observed.filter((item) => item !== target);
  }
  disconnect() {
    this.disconnected = true;
  }
}

function todo(id: string, status: string, content = `任务 ${id}`, priority = 'medium'): TodoItem {
  return { id, status, content, priority };
}

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

const flush = () =>
  Promise.resolve()
    .then(() => Promise.resolve())
    .then(() => Promise.resolve());

beforeEach(() => {
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
  mounted = false;
  onNotice = vi.fn();
  handlers.clear();
  getTodos.mockReset().mockResolvedValue([]);
  listen.mockReset().mockImplementation((name: string, handler: Handler) => {
    handlers.set(name, handler);
    return Promise.resolve(vi.fn());
  });
  ResizeObserverMock.instances = [];
  scrollIntoView = vi.fn();
  Element.prototype.scrollIntoView = scrollIntoView;
  vi.stubGlobal('ResizeObserver', ResizeObserverMock);
  vi.stubGlobal('CSS', { escape: (value: string) => value });
  vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => {
    callback(0);
    return 1;
  });
  vi.stubGlobal('cancelAnimationFrame', vi.fn());
});

afterEach(() => {
  if (mounted) act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

async function render(sessionId = 's1', hidden = false) {
  await act(async () => {
    mounted = true;
    root.render(<ChatTodos sessionId={sessionId} onNotice={onNotice} hidden={hidden} />);
    await flush();
  });
}

async function emit(name: string, payload: unknown) {
  await act(async () => {
    handlers.get(name)?.({ payload });
    await flush();
  });
}

async function click(element: Element) {
  await act(async () => {
    element.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    await flush();
  });
}

const trigger = () => container.querySelector<HTMLButtonElement>('.chat-todos-head')!;
const drawer = () => container.querySelector<HTMLElement>('.chat-todos-drawer');

describe('ChatTodos 数据与状态契约', () => {
  it('空清单不渲染，但保留初始读取和双事件订阅', async () => {
    await render();
    expect(container.innerHTML).toBe('');
    expect(getTodos).toHaveBeenCalledWith('s1');
    expect(handlers.has('session-todos-s1')).toBe(true);
    expect(handlers.has('chat-notice-s1')).toBe(true);
    await emit('chat-notice-s1', '上下文已压缩');
    expect(onNotice).toHaveBeenCalledWith('上下文已压缩');
  });

  it('hidden 模式不显示清单，仍应用快照并转发通知', async () => {
    await render('s1', true);
    await emit('session-todos-s1', [todo('1', 'pending')]);
    await emit('chat-notice-s1', '隐藏模式通知');
    expect(container.innerHTML).toBe('');
    expect(onNotice).toHaveBeenCalledWith('隐藏模式通知');
    await render('s1', false);
    expect(trigger().textContent).toContain('任务 1');
  });

  it('单任务全完成显示真实进度、状态 SVG 与文字，不用文本对勾', async () => {
    getTodos.mockResolvedValue([todo('1', 'completed', '交付结果')]);
    await render();
    const progress = container.querySelector('[role="progressbar"]')!;
    expect(progress.getAttribute('aria-valuenow')).toBe('100');
    expect(trigger().getAttribute('aria-expanded')).toBe('false');
    expect(trigger().getAttribute('aria-controls')).toBeTruthy();
    expect(trigger().textContent).toContain('已完成');
    expect(trigger().textContent).not.toContain('✓');
    expect(container.querySelector('.chat-todos-summary-status svg')).not.toBeNull();
  });

  it('多任务、长文本、取消和各优先级在详情中完整表达', async () => {
    const longText = `需要核对这个包含很长说明与换行语义的实施步骤 ${'长文本'.repeat(24)}`;
    getTodos.mockResolvedValue([
      todo('1', 'pending', longText, 'high'),
      todo('2', 'in_progress', '正在执行当前步骤', 'medium'),
      todo('3', 'completed', '已经完成', 'low'),
      todo('4', 'cancelled', '已经取消', 'high'),
    ]);
    await render();
    await click(trigger());
    expect(container.querySelector('[role="progressbar"]')?.getAttribute('aria-valuenow')).toBe('25');
    expect(drawer()?.getAttribute('role')).toBe('region');
    expect(drawer()?.getAttribute('aria-label')).toBe('任务详情');
    expect(container.querySelector('[role="dialog"]')).toBeNull();
    expect(container.querySelectorAll('.chat-todo')).toHaveLength(4);
    expect(container.querySelectorAll('.chat-todo-status svg')).toHaveLength(4);
    for (const label of ['待执行', '执行中', '已完成', '已取消', '高优先级', '中优先级', '低优先级']) {
      expect(drawer()?.textContent).toContain(label);
    }
    expect(drawer()?.textContent).toContain(longText);
    expect(container.querySelector('[aria-current="step"]')?.textContent).toContain('正在执行当前步骤');
    expect(scrollIntoView).toHaveBeenCalledWith({ block: 'nearest' });
  });
});

describe('ChatTodos 刷新、竞态与生命周期', () => {
  it('手动刷新有非颜色反馈，失败说明下一步', async () => {
    getTodos.mockResolvedValue([todo('1', 'pending')]);
    await render();
    await click(trigger());
    const pending = deferred<TodoItem[]>();
    getTodos.mockImplementationOnce(() => pending.promise);
    const refresh = container.querySelector<HTMLButtonElement>('.chat-todos-refresh')!;
    expect(refresh.getAttribute('aria-label')).toBe('刷新任务清单');
    await click(refresh);
    expect(refresh.disabled).toBe(true);
    expect(drawer()?.textContent).toContain('刷新中');
    await act(async () => {
      pending.reject(new Error('offline'));
      await flush();
    });
    // Toast 统一 portal 到 body,断言在 document 层取提示文本
    const toastEl = document.querySelector('.toast');
    expect(toastEl?.textContent).toContain('任务进度刷新失败');
    expect(toastEl?.textContent).toContain('重试');
    expect(refresh.disabled).toBe(false);
  });

  it('会话切换忽略迟到的旧响应、旧快照和旧通知', async () => {
    const first = deferred<TodoItem[]>();
    const second = deferred<TodoItem[]>();
    getTodos.mockImplementation((id: string) => (id === 's1' ? first.promise : second.promise));
    await render('s1');
    await render('s2');
    await act(async () => {
      second.resolve([todo('new', 'pending', '新会话任务')]);
      await flush();
    });
    await emit('session-todos-s1', [todo('old-event', 'pending', '旧会话事件')]);
    await emit('chat-notice-s1', '旧会话通知');
    await act(async () => {
      first.resolve([todo('old-response', 'pending', '旧会话响应')]);
      await flush();
    });
    expect(trigger().textContent).toContain('新会话任务');
    expect(trigger().textContent).not.toContain('旧会话');
    expect(onNotice).not.toHaveBeenCalledWith('旧会话通知');
  });

  it('卸载后迟到事件不再更新状态或转发通知', async () => {
    getTodos.mockResolvedValue([todo('1', 'pending')]);
    await render();
    act(() => {
      root.unmount();
      mounted = false;
    });
    expect(() => handlers.get('session-todos-s1')?.({ payload: [todo('2', 'pending')] })).not.toThrow();
    expect(() => handlers.get('chat-notice-s1')?.({ payload: '迟到通知' })).not.toThrow();
    expect(onNotice).not.toHaveBeenCalled();
  });

  it('Esc 收起并还焦，观察器在关闭与卸载时断开', async () => {
    getTodos.mockResolvedValue([todo('1', 'pending')]);
    await render();
    expect(ResizeObserverMock.instances).toHaveLength(0);
    // 契约修正:高度锚点是紧凑栏本身(ChatTodos 根节点),
    // 观察它能覆盖输入框长高/窗口缩放导致的可用空间变化;
    // 观察一个无类名的外部 div 无法由真实布局事件触发。
    const anchor = container.querySelector('.chat-todos')!;
    await click(trigger());
    const observer = ResizeObserverMock.instances[0];
    expect(observer).toBeDefined();
    expect(observer.observed).toContain(anchor);
    const refresh = container.querySelector<HTMLButtonElement>('.chat-todos-refresh')!;
    refresh.focus();
    await act(async () => {
      refresh.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
      await flush();
    });
    expect(drawer()).toBeNull();
    expect(trigger().getAttribute('aria-expanded')).toBe('false');
    expect(document.activeElement).toBe(trigger());
    expect(observer.disconnected).toBe(true);
    await click(trigger());
    const reopened = ResizeObserverMock.instances.at(-1)!;
    act(() => {
      root.unmount();
      mounted = false;
    });
    expect(reopened.disconnected).toBe(true);
  });

  it('没有进行中任务时不启动耗时计时器', async () => {
    const interval = vi.spyOn(window, 'setInterval');
    getTodos.mockResolvedValue([todo('1', 'completed'), todo('2', 'cancelled')]);
    await render();
    await click(trigger());
    expect(interval).not.toHaveBeenCalled();
  });
});
