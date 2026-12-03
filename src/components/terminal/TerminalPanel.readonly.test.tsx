// @vitest-environment jsdom
//! Agent 只读标签的冻结测试(§7.1 双通道信任模型)。
//!
//! 不变量:
//! - Agent 命令以只读标签出现在终端面板,内容来自工具轨迹
//! - 只读标签不调用 terminal_input(键盘输入不进入任何 PTY)
//! - 无 PTY 时只读标签可直接可见,「停止」按钮不可用

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const inputMock = vi.fn();
const createMock = vi.fn();

vi.mock('../../lib/ipc/terminal', () => ({
  terminalListShells: () => Promise.resolve([{ kind: 'powershell', path: 'powershell.exe', available: true }]),
  terminalList: () => Promise.resolve([]),
  terminalCreate: (...a: unknown[]) => createMock(...a),
  terminalStop: () => Promise.resolve(),
  terminalReplay: () => Promise.resolve([]),
  terminalInput: (...a: unknown[]) => inputMock(...a),
  terminalResize: () => Promise.resolve(),
  watchTerminalOutput: () => Promise.resolve(() => {}),
  watchTerminalExit: () => Promise.resolve(() => {}),
}));

vi.mock('./TerminalView', () => ({
  TerminalView: ({ terminalId }: { terminalId: string }) => <div data-testid="term-view">{terminalId}</div>,
}));

import { TerminalPanel } from './TerminalPanel';
import type { SessionTrace } from '../../lib/toolTrace';
import { useTerminalsStore } from '../../stores/terminals';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const traces: SessionTrace[] = [
  {
    messageId: 1,
    created: '',
    trace: {
      server: 'builtin',
      tool: 'shell_exec',
      ok: true,
      content: 'done: 42 files',
      args: 'pnpm test',
      elapsedMs: 120,
      taskId: null,
      logId: null,
    },
  },
];

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  useTerminalsStore.setState({ byKey: {} });
  inputMock.mockClear();
  createMock.mockClear();
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

const render = async (agentTraces: SessionTrace[]) => {
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
  await act(() => {
    root.render(<TerminalPanel cwd="D:/repo" sessionId="sess-1" agentTraces={agentTraces} />);
    return Promise.resolve();
  });
  await act(() => Promise.resolve().then(() => Promise.resolve()));
};

describe('TerminalPanel Agent 只读标签', () => {
  it('有命令轨迹时出现只读标签,并默认只展示命令摘要', async () => {
    await render(traces);
    expect(container.textContent).toContain('Agent 任务');
    expect(container.textContent).toContain('pnpm test');
    expect(container.textContent).not.toContain('done: 42 files');
    // 只读:任何键盘输入都不会调用 IPC
    expect(inputMock).not.toHaveBeenCalled();
  });

  it('无轨迹时不出现只读标签', async () => {
    await render([]);
    expect(container.textContent).not.toContain('Agent 任务');
  });

  it('只读标签激活时停止按钮不可用', async () => {
    await render(traces);
    const stop = container.querySelector<HTMLButtonElement>('button[title="停止当前终端"]');
    expect(stop?.disabled).toBe(true);
  });

  it('只读视图不渲染 xterm 实例', async () => {
    await render(traces);
    expect(container.querySelector('[data-testid="term-view"]')).toBeNull();
  });
});
