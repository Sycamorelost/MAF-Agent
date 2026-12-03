// @vitest-environment jsdom
//! 终端面板的时序竞态回归。
//!
//! 实测可复现:点「+」后立刻点停止,停止点击早于终端注册,被丢弃,
//! 于是留下一个用户以为已经关掉的终端。这里钉住"创建期间点停止 = 取消创建"。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const createMock = vi.fn();
const stopMock = vi.fn();
const listMock = vi.fn();

vi.mock('../../lib/ipc/terminal', () => ({
  terminalListShells: () => Promise.resolve([{ kind: 'powershell', path: 'powershell.exe', available: true }]),
  terminalList: (...a: unknown[]) => listMock(...a),
  terminalCreate: (...a: unknown[]) => createMock(...a),
  terminalStop: (...a: unknown[]) => stopMock(...a),
  terminalReplay: () => Promise.resolve([]),
  terminalInput: () => Promise.resolve(),
  terminalResize: () => Promise.resolve(),
  watchTerminalOutput: () => Promise.resolve(() => {}),
  watchTerminalExit: () => Promise.resolve(() => {}),
}));

// xterm 依赖真实布局,这里替换成占位
vi.mock('./TerminalView', () => ({
  TerminalView: ({ terminalId, focusTick }: { terminalId: string; focusTick?: number }) => (
    <div data-testid="term-view">
      {terminalId}#{focusTick ?? 0}
    </div>
  ),
}));

import { TerminalPanel } from './TerminalPanel';
import { useTerminalsStore } from '../../stores/terminals';

const KEY = 's:sess-1';

// React 19 需要显式声明处于 act 环境,否则 act() 不生效并刷警告
(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let container: HTMLDivElement;
let root: Root;

const setup = async () => {
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
  await act(() => {
    root.render(<TerminalPanel cwd="D:/repo" sessionId="sess-1" />);
    return Promise.resolve();
  });
  // 让 listShells / terminalList 的 promise 结算
  await act(() => Promise.resolve().then(() => Promise.resolve()));
};

const clickByTitle = async (title: string) => {
  const btn = container.querySelector<HTMLButtonElement>(`button[title="${title}"]`);
  expect(btn).not.toBeNull();
  await act(() => {
    btn!.click();
    return Promise.resolve();
  });
};

beforeEach(() => {
  useTerminalsStore.setState({ byKey: {} });
  createMock.mockReset();
  stopMock.mockReset();
  listMock.mockReset();
  stopMock.mockResolvedValue(undefined);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

describe('TerminalPanel 创建/停止竞态', () => {
  it('已有终端时,点 + 后立刻点停止 → 新终端被回收,不残留标签', async () => {
    // 后端已有 1 个存活终端,面板直接认领,不再自动创建
    listMock.mockResolvedValue([
      { id: 'old-1', session_id: 'sess-1', cwd: 'D:/repo', shell: 'powershell.exe', started_at_ms: 0, exit_code: null },
    ]);
    await setup();
    expect(useTerminalsStore.getState().byKey[KEY]!.tabs.map((t) => t.id)).toEqual(['old-1']);

    // 让创建挂起,模拟"还在路上"
    let resolveCreate: (v: { terminal_id: string }) => void = () => {};
    createMock.mockImplementation(
      () => new Promise<{ terminal_id: string }>((res) => (resolveCreate = res)),
    );

    await clickByTitle('新建终端');
    // 创建未完成时点停止:既取消这次创建,也关掉当前已有的终端
    await clickByTitle('停止当前终端');

    expect(stopMock).toHaveBeenCalledWith('old-1');

    // 创建完成后:新终端也必须被回收,且不登记标签
    await act(() => {
      resolveCreate({ terminal_id: 'new-2' });
      return Promise.resolve().then(() => Promise.resolve());
    });
    expect(stopMock).toHaveBeenCalledWith('new-2');
    expect(useTerminalsStore.getState().byKey[KEY]!.tabs.map((t) => t.id)).toEqual([]);
  });

  it('创建成功后正常登记标签(无取消时)', async () => {
    listMock.mockResolvedValue([
      { id: 'old-1', session_id: 'sess-1', cwd: 'D:/repo', shell: 'powershell.exe', started_at_ms: 0, exit_code: null },
    ]);
    await setup();
    createMock.mockResolvedValue({ terminal_id: 'new-2' });

    await clickByTitle('新建终端');
    await act(() => Promise.resolve().then(() => Promise.resolve()));

    expect(stopMock).not.toHaveBeenCalled();
    expect(useTerminalsStore.getState().byKey[KEY]!.tabs.map((t) => t.id)).toEqual(['old-1', 'new-2']);
  });

  it('挂载时若后端没有终端,不自动创建(避免"清空后又凭空冒出一个")', async () => {
    listMock.mockResolvedValue([]);
    await setup();
    await act(() => Promise.resolve().then(() => Promise.resolve()));
    expect(createMock).not.toHaveBeenCalled();
    expect(useTerminalsStore.getState().byKey[KEY]!.tabs).toHaveLength(0);
  });

  it('停止按钮读实时 store,不用闭包里的过期 activeId', async () => {
    listMock.mockResolvedValue([
      { id: 'old-1', session_id: 'sess-1', cwd: 'D:/repo', shell: 'powershell.exe', started_at_ms: 0, exit_code: null },
    ]);
    await setup();

    // 模拟 addTab 刚发生、组件还没重渲染的窗口:
    // 此刻闭包里的 activeId 仍是 old-1,但真实激活的是 ghost-9
    await act(() => {
      useTerminalsStore.getState().addTab(KEY, 'ghost-9');
      return Promise.resolve();
    });
    await clickByTitle('停止当前终端');

    // 必须停掉真正激活的那个,否则会留下一个"点了停止却还在"的终端
    expect(stopMock).toHaveBeenCalledWith('ghost-9');
    expect(stopMock).not.toHaveBeenCalledWith('old-1');
  });
});

describe('TerminalPanel 极端操作', () => {
  it('同一次事件循环里连点两次 + 只创建一个终端', async () => {
    listMock.mockResolvedValue([]);
    await setup();
    let resolveCreate: (v: { terminal_id: string }) => void = () => {};
    createMock.mockImplementation(
      () => new Promise<{ terminal_id: string }>((res) => (resolveCreate = res)),
    );

    const btn = container.querySelector<HTMLButtonElement>('button[title="新建终端"]')!;
    // 手抖双击:两次 click 都在同一个渲染结果上,闭包里的 busy 还是 false
    await act(() => {
      btn.click();
      btn.click();
      return Promise.resolve();
    });
    expect(createMock).toHaveBeenCalledTimes(1);
    await act(() => {
      resolveCreate({ terminal_id: 'only-1' });
      return Promise.resolve().then(() => Promise.resolve());
    });
    expect(useTerminalsStore.getState().byKey[KEY]!.tabs.map((t) => t.id)).toEqual(['only-1']);
  });

  it('没有终端时点停止是空操作,不发 IPC 也不抛错', async () => {
    listMock.mockResolvedValue([]);
    await setup();
    await clickByTitle('停止当前终端');
    expect(stopMock).not.toHaveBeenCalled();
  });

  it('卸载(切走)不结束 PTY,重挂时认领回来而不是新建', async () => {
    listMock.mockResolvedValue([
      { id: 'live-1', session_id: 'sess-1', cwd: 'D:/repo', shell: 'powershell.exe', started_at_ms: 0, exit_code: null },
    ]);
    await setup();
    expect(useTerminalsStore.getState().byKey[KEY]!.tabs.map((t) => t.id)).toEqual(['live-1']);

    // 切走:只卸载,不能停 PTY
    act(() => root.unmount());
    expect(stopMock).not.toHaveBeenCalled();

    // 切回来:重新挂载同一工作区
    container.remove();
    await setup();
    expect(createMock).not.toHaveBeenCalled();
    expect(useTerminalsStore.getState().byKey[KEY]!.tabs.map((t) => t.id)).toEqual(['live-1']);
  });

  it('切换会话时不同工作区互不串台', async () => {
    listMock.mockResolvedValue([
      { id: 'live-1', session_id: 'sess-1', cwd: 'D:/repo', shell: 'powershell.exe', started_at_ms: 0, exit_code: null },
    ]);
    await setup();
    expect(useTerminalsStore.getState().byKey[KEY]!.tabs).toHaveLength(1);

    await act(() => {
      root.render(<TerminalPanel cwd="D:/repo" sessionId="sess-2" />);
      return Promise.resolve().then(() => Promise.resolve());
    });
    // sess-2 后端没有终端 → 空态,且不能把 sess-1 的标签借过来
    expect(useTerminalsStore.getState().byKey['s:sess-2']?.tabs ?? []).toHaveLength(0);
    expect(useTerminalsStore.getState().byKey[KEY]!.tabs.map((t) => t.id)).toEqual(['live-1']);
  });

  it('点终端标签本身会要求再抢一次焦点(键盘输入才不会落空)', async () => {
    listMock.mockResolvedValue([
      { id: 'old-1', session_id: 'sess-1', cwd: 'D:/repo', shell: 'powershell.exe', started_at_ms: 0, exit_code: null },
    ]);
    await setup();
    const view = () => container.querySelector('[data-testid="term-view"]')!.textContent;
    expect(view()).toBe('old-1#0');

    const tab = container.querySelector<HTMLButtonElement>('button[role="tab"]')!;
    await act(() => {
      tab.click();
      return Promise.resolve();
    });
    expect(view()).toBe('old-1#1');
  });
});
