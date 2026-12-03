//! 命令名回归:前端 invoke 的 name 必须与 Rust #[tauri::command] 完全一致。
//! 曾经把 terminal_create 写成 terminalCreate,导致终端页签直接报
//! 「Command terminalCreate not found」—— 这类错没法靠类型检查发现,只能钉死。

import { describe, expect, it, vi } from 'vitest';

const calls: { cmd: string; args: unknown }[] = [];
vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args: unknown) => {
    calls.push({ cmd, args });
    return Promise.resolve([]);
  },
}));

import {
  terminalCreate,
  terminalInput,
  terminalList,
  terminalListShells,
  terminalReplay,
  terminalResize,
  terminalStop,
} from './terminal';

describe('terminal IPC 命令名', () => {
  it('与后端注册的 snake_case 名称一致', async () => {
    calls.length = 0;
    await terminalListShells();
    await terminalCreate({ shell: 'powershell.exe' });
    await terminalInput('t1', 'ls');
    await terminalResize('t1', 80, 24);
    await terminalStop('t1');
    await terminalList();
    await terminalReplay('t1', 0, 100);
    expect(calls.map((c) => c.cmd)).toEqual([
      'terminal_list_shells',
      'terminal_create',
      'terminal_input',
      'terminal_resize',
      'terminal_stop',
      'terminal_list',
      'terminal_replay',
    ]);
  });

  it('replay 按 afterSeq 拉取,用于重挂恢复屏幕', async () => {
    calls.length = 0;
    await terminalReplay('t1', 42, 500);
    expect(calls[0]).toEqual({
      cmd: 'terminal_replay',
      args: { terminalId: 't1', afterSeq: 42, limit: 500 },
    });
  });

  it('create 的参数包在 input 里', async () => {
    calls.length = 0;
    await terminalCreate({ shell: 'cmd.exe', cwd: 'D:/x', cols: 90, rows: 30 });
    expect(calls[0].args).toEqual({
      input: { shell: 'cmd.exe', cwd: 'D:/x', cols: 90, rows: 30 },
    });
  });
});
