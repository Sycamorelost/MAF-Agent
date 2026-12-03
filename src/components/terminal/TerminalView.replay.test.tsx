// @vitest-environment jsdom
//! TerminalView 的回放 / 实时流交错回归。
//!
//! 这些顺序在实机上高频出现(切回项目、快速切页签),而在 jsdom 里必须手动摆出来:
//! - 回放还没结算时实时块先到
//! - 回放与实时流 seq 重叠 / 重复
//! - 回放失败(终端已被停)之后实时流仍要能写
//! - 卸载后迟到的回放不得再写(否则抛 "write after dispose")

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

const renderView = async () => {
  root = createRoot(container);
  await act(async () => {
    root.render(<TerminalView terminalId="t1" />);
    await Promise.resolve();
  });
  await flush();
};

/** 让回放挂起,由用例决定何时结算。 */
const deferReplay = () => {
  let resolve: (v: unknown[]) => void = () => {};
  H.replay = () =>
    new Promise<unknown[]>((res) => {
      resolve = res;
    });
  return (chunks: unknown[]) => resolve(chunks);
};

beforeEach(() => {
  resetHarness();
  (globalThis as unknown as { ResizeObserver: unknown }).ResizeObserver = StubResizeObserver;
  container = document.createElement('div');
  document.body.appendChild(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

describe('TerminalView 回放与实时流交错', () => {
  it('回放未结算前到达的实时块被缓存,回放后按 seq 去重写出', async () => {
    const finish = deferReplay();
    await renderView();

    // 订阅已建立,但回放还在路上:此刻来的实时块必须缓存而不是直接写
    await emitOutput(5, 'live-5');
    expect(H.terms[0].written).toEqual([]);

    await act(async () => {
      finish([
        { seq: 1, data: 'r1' },
        { seq: 2, data: 'r2' },
        { seq: 3, data: 'r3' },
      ]);
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(H.terms[0].written).toEqual(['r1', 'r2', 'r3', 'live-5']);
  });

  it('与回放重叠的缓存块被丢弃,不会重复写同一段输出', async () => {
    const finish = deferReplay();
    await renderView();
    // 与回放范围重叠(seq 2 已在回放里)
    await emitOutput(2, 'dup-2');

    await act(async () => {
      finish([
        { seq: 1, data: 'r1' },
        { seq: 2, data: 'r2' },
      ]);
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(H.terms[0].written).toEqual(['r1', 'r2']);
  });

  it('回放失败(终端已被停)后实时流仍然可用', async () => {
    H.replay = () => Promise.reject(new Error('terminal not found'));
    await renderView();
    await emitOutput(7, 'after-fail');
    expect(H.terms[0].written).toEqual(['after-fail']);
  });

  it('重复 seq 只写一次,乱序的旧 seq 被忽略', async () => {
    await renderView();
    await emitOutput(4, 'a');
    await emitOutput(4, 'a-again');
    await emitOutput(3, 'stale');
    await emitOutput(5, 'b');
    expect(H.terms[0].written).toEqual(['a', 'b']);
  });

  it('卸载后迟到的回放块不再写(避免 write after dispose)', async () => {
    const finish = deferReplay();
    await renderView();
    const term = H.terms[0];

    await act(async () => {
      root.unmount();
      await Promise.resolve();
    });
    expect(term.disposed).toBe(true);

    await act(async () => {
      finish([{ seq: 1, data: 'late' }]);
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(term.written).toEqual([]);

    // 重新挂一个空 root,供 afterEach 卸载
    root = createRoot(container);
    await act(async () => {
      root.render(<div />);
      await Promise.resolve();
    });
  });

  it('退出事件写入提示并回调 exit_code', async () => {
    const onExit = vi.fn();
    root = createRoot(container);
    await act(async () => {
      root.render(<TerminalView terminalId="t1" onExit={onExit} />);
      await Promise.resolve();
    });
    await flush();

    await act(async () => {
      for (const cb of H.exitHandlers) cb({ terminal_id: 't1', exit_code: 3 });
      await Promise.resolve();
    });
    expect(onExit).toHaveBeenCalledWith(3);
    expect(H.terms[0].written.join('')).toContain('code=3');
  });
});
