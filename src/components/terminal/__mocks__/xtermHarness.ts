//! TerminalView 测试共用的 xterm / IPC 桩。
//!
//! 放在 `__mocks__` 下:该目录被覆盖率统计排除(它只是测试脚手架,不是产品代码)。
//! 用法(测试文件里必须保留 vi.mock,工厂内部再动态引用这里):
//!
//! ```ts
//! vi.mock('@xterm/xterm', async () => (await import('./__mocks__/xtermHarness')).xtermModule());
//! vi.mock('../../lib/ipc/terminal', async () => (await import('./__mocks__/xtermHarness')).ipcModule());
//! ```
//!
//! 注意每个测试文件会有独立的模块实例,因此 H 天然是按文件隔离的。

export interface FakeTerm {
  cols: number;
  rows: number;
  written: string[];
  disposed: boolean;
  dataCb: ((d: string) => void) | null;
  ta: HTMLTextAreaElement | null;
  failFocusLeft: number;
  focus: () => void;
}

export const H = {
  terms: [] as FakeTerm[],
  outputHandlers: [] as ((p: { terminal_id: string; seq: number; data: string }) => void)[],
  exitHandlers: [] as ((p: { terminal_id: string; exit_code: number | null }) => void)[],
  replay: null as null | ((id: string, after: number, limit: number) => Promise<unknown[]>),
  inputCalls: [] as { id: string; data: string }[],
  resizeCalls: 0,
  focusFailTimes: 0,
};

export function resetHarness() {
  H.terms = [];
  H.outputHandlers = [];
  H.exitHandlers = [];
  H.inputCalls = [];
  H.resizeCalls = 0;
  H.focusFailTimes = 0;
  H.replay = () => Promise.resolve([]);
}

class FakeTerminal {
  cols = 80;
  rows = 24;
  written: string[] = [];
  disposed = false;
  dataCb: ((d: string) => void) | null = null;
  ta: HTMLTextAreaElement | null = null;
  failFocusLeft = H.focusFailTimes;

  constructor() {
    H.terms.push(this);
  }
  loadAddon() {
    /* noop */
  }
  open(host: HTMLElement) {
    const ta = document.createElement('textarea');
    host.appendChild(ta);
    this.ta = ta;
  }
  write(d: string) {
    if (this.disposed) throw new Error('write after dispose');
    this.written.push(d);
  }
  focus() {
    // 模拟 xterm 的 open() 内部重建 helper textarea 把焦点抢走:
    // 前 N 次聚焦不落地,组件必须靠自己重试收敛。
    if (this.failFocusLeft > 0) {
      this.failFocusLeft -= 1;
      return;
    }
    this.ta?.focus();
  }
  onData(cb: (d: string) => void) {
    this.dataCb = cb;
    return {
      dispose: () => {
        this.dataCb = null;
      },
    };
  }
  dispose() {
    this.disposed = true;
    this.ta?.remove();
  }
}

export function xtermModule() {
  return { Terminal: FakeTerminal };
}

export function ipcModule() {
  return {
    terminalInput: (id: string, data: string) => {
      H.inputCalls.push({ id, data });
      return Promise.resolve();
    },
    terminalResize: () => {
      H.resizeCalls += 1;
      return Promise.resolve();
    },
    terminalReplay: (id: string, after: number, limit: number) => {
      if (!H.replay) return Promise.resolve([]);
      return H.replay(id, after, limit);
    },
    watchTerminalOutput: (
      _id: string,
      cb: (p: { terminal_id: string; seq: number; data: string }) => void,
    ) => {
      H.outputHandlers.push(cb);
      return Promise.resolve(() => {});
    },
    watchTerminalExit: (
      _id: string,
      cb: (p: { terminal_id: string; exit_code: number | null }) => void,
    ) => {
      H.exitHandlers.push(cb);
      return Promise.resolve(() => {});
    },
  };
}

export class StubResizeObserver {
  observe() {}
  unobserve() {}
  disconnect() {}
}
