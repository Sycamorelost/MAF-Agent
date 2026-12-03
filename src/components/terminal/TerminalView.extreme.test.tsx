// @vitest-environment jsdom
//! TerminalView 的焦点与性能埋点回归。
//!
//! 焦点这块是实机最容易"偶发失效"的地方:xterm 的 open() 内部走 rAF 布局,
//! 可能在聚焦之后重建 helper textarea 并夺走焦点;切页签回来时焦点也会被按钮抢走。
//! 这里钉住"不可见不抢焦点、变可见必须真的落进终端、失败要重试收敛"。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@xterm/xterm', async () => (await import('./__mocks__/xtermHarness')).xtermModule());
vi.mock('@xterm/addon-fit', () => ({ FitAddon: class { fit() { /* noop */ } } }));
vi.mock('@xterm/addon-web-links', () => ({ WebLinksAddon: class {} }));
vi.mock('../../lib/ipc/terminal', async () =>
  (await import('./__mocks__/xtermHarness')).ipcModule(),
);

import { TerminalView } from './TerminalView';
import { perfTracker } from '../../lib/perf/marks';
import { H, StubResizeObserver, resetHarness } from './__mocks__/xtermHarness';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let container: HTMLDivElement;
let root: Root;

const flush = async () => {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
};

const emitOutput = async (seq: number, data: string) => {
  await act(async () => {
    for (const cb of H.outputHandlers) cb({ terminal_id: 't1', seq, data });
    await Promise.resolve();
  });
};

const renderView = async (props: { active?: boolean; readOnly?: boolean } = {}) => {
  root = createRoot(container);
  await act(async () => {
    root.render(<TerminalView terminalId="t1" {...props} />);
    await Promise.resolve();
  });
  await flush();
};

beforeEach(() => {
  resetHarness();
  perfTracker.clear();
  (globalThis as unknown as { ResizeObserver: unknown }).ResizeObserver = StubResizeObserver;
  container = document.createElement('div');
  document.body.appendChild(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.useRealTimers();
});

describe('TerminalView 焦点极端情况', () => {
  it('active=false 时不抢焦点,变可见后必须真的落进终端', async () => {
    await renderView({ active: false });
    const term = H.terms[0];
    expect(container.contains(document.activeElement)).toBe(false);

    await act(async () => {
      root.render(<TerminalView terminalId="t1" active />);
      await Promise.resolve();
    });
    await flush();
    expect(container.contains(document.activeElement)).toBe(true);
    expect(term.disposed).toBe(false);
  });

  it('xterm 重建 textarea 导致前几次聚焦失败时,重试到落地为止', async () => {
    H.focusFailTimes = 3;
    vi.useFakeTimers();
    await renderView({ active: true });
    expect(container.contains(document.activeElement)).toBe(false);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(100);
      await vi.advanceTimersByTimeAsync(100);
    });
    expect(container.contains(document.activeElement)).toBe(false);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(100);
    });
    expect(container.contains(document.activeElement)).toBe(true);
  });

  it('focusTick 递增会再抢一次焦点(用户点了终端标签之后)', async () => {
    root = createRoot(container);
    await act(async () => {
      root.render(<TerminalView terminalId="t1" active focusTick={0} />);
      await Promise.resolve();
    });
    await flush();
    expect(container.contains(document.activeElement)).toBe(true);

    // 模拟焦点被标签按钮抢走
    const btn = document.createElement('button');
    document.body.appendChild(btn);
    btn.focus();
    expect(container.contains(document.activeElement)).toBe(false);

    await act(async () => {
      root.render(<TerminalView terminalId="t1" active focusTick={1} />);
      await Promise.resolve();
    });
    await flush();
    expect(container.contains(document.activeElement)).toBe(true);
    btn.remove();
  });

  it('只读标签不把键盘输入写进 PTY', async () => {
    await renderView();
    expect(H.terms[0].dataCb).not.toBeNull();
    await act(async () => {
      H.terms[0].dataCb!('ls\r');
      await Promise.resolve();
    });
    expect(H.inputCalls).toEqual([{ id: 't1', data: 'ls\r' }]);
  });

  it('只读模式完全不下发输入', async () => {
    await renderView({ readOnly: true });
    expect(H.terms[0].dataCb).toBeNull();
    expect(H.inputCalls).toEqual([]);
  });
});

describe('TerminalView 重渲染稳定性', () => {
  it('父组件重渲染(传入新的 onExit)不重建 xterm,且新回调仍生效', async () => {
    root = createRoot(container);
    await act(async () => {
      root.render(<TerminalView terminalId="t1" onExit={() => {}} />);
      await Promise.resolve();
    });
    await flush();
    expect(H.terms).toHaveLength(1);

    // 调用方每次渲染都会传新的箭头函数:绝不能因此销毁并重建终端,
    // 否则整屏重绘、重新回放、焦点丢失,表现就是"输入偶发失效"。
    const spy = vi.fn();
    await act(async () => {
      root.render(<TerminalView terminalId="t1" onExit={spy} />);
      await Promise.resolve();
    });
    await flush();
    expect(H.terms).toHaveLength(1);
    expect(H.terms[0].disposed).toBe(false);

    await act(async () => {
      for (const cb of H.exitHandlers) cb({ terminal_id: 't1', exit_code: 2 });
      await Promise.resolve();
    });
    expect(spy).toHaveBeenCalledWith(2);
  });
});

describe('TerminalView 性能埋点(§9.2)', () => {
  it('输入→首块回显记一条 terminal.echo', async () => {
    await renderView();
    await act(async () => {
      H.terms[0].dataCb!('l');
      await Promise.resolve();
    });
    expect(perfTracker.samples('terminal.echo')).toHaveLength(0);

    await emitOutput(1, 'l');
    const samples = perfTracker.samples('terminal.echo');
    expect(samples).toHaveLength(1);
    expect(samples[0].durationMs).toBeGreaterThanOrEqual(0);
  });

  it('回放块不算回显时延(只有实时流记账)', async () => {
    H.replay = () =>
      Promise.resolve([
        { seq: 1, data: 'old-1' },
        { seq: 2, data: 'old-2' },
      ]);
    await renderView();
    await act(async () => {
      H.terms[0].dataCb!('x');
      await Promise.resolve();
    });
    await emitOutput(3, 'x');
    expect(perfTracker.samples('terminal.echo')).toHaveLength(1);
  });

  it('迟到的无关输出(>2s)不记为回显', async () => {
    vi.useFakeTimers();
    await renderView();
    await act(async () => {
      H.terms[0].dataCb!('pwd');
      await Promise.resolve();
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(3000);
    });
    await emitOutput(1, 'C:/some/long/command/output');
    expect(perfTracker.samples('terminal.echo')).toHaveLength(0);
  });
});
