//! PTY 终端 IPC 前端包装 —— 所有调用通过 invoke,输出通过 event 订阅。

import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface ShellProfile {
  kind: 'powershell' | 'cmd' | 'custom';
  path: string;
  available: boolean;
}

export const terminalListShells = () =>
  invoke<ShellProfile[]>('terminal_list_shells');

export interface TerminalCreateInput {
  shell?: string;
  cwd?: string | null;
  cols?: number;
  rows?: number;
  session_id?: string | null;
}

export interface TerminalCreateResult {
  terminal_id: string;
  cwd: string;
  shell: string;
  cols: number;
  rows: number;
}

export const terminalCreate = (input: TerminalCreateInput) =>
  invoke<TerminalCreateResult>('terminal_create', { input });

export const terminalInput = (terminalId: string, data: string) =>
  invoke<void>('terminal_input', { input: { terminal_id: terminalId, data } });

export const terminalResize = (terminalId: string, cols: number, rows: number) =>
  invoke<void>('terminal_resize', { input: { terminal_id: terminalId, cols, rows } });

export const terminalStop = (terminalId: string) =>
  invoke<void>('terminal_stop', { terminalId });

export interface TerminalSummary {
  id: string;
  session_id: string | null;
  cwd: string;
  shell: string;
  started_at_ms: number;
  exit_code: number | null;
}

export const terminalList = () => invoke<TerminalSummary[]>('terminal_list');

/** 取 `afterSeq` 之后的输出(面板重挂/切回项目时恢复屏幕)。 */
export const terminalReplay = (terminalId: string, afterSeq = 0, limit = 2000) =>
  invoke<TerminalOutputPayload[]>('terminal_replay', {
    terminalId,
    afterSeq,
    limit,
  });

export interface TerminalOutputPayload {
  terminal_id: string;
  seq: number;
  data: string;
}

export interface TerminalExitPayload {
  terminal_id: string;
  exit_code: number | null;
}

/** 订阅 PTY 输出事件(每个 terminal_id 独立订阅)。 */
export const watchTerminalOutput = (
  terminalId: string,
  handler: (event: TerminalOutputPayload) => void,
): Promise<UnlistenFn> =>
  listen<TerminalOutputPayload>('terminal_output', (e) => {
    if (e.payload?.terminal_id === terminalId) handler(e.payload);
  });

/** 订阅 PTY 退出事件。 */
export const watchTerminalExit = (
  terminalId: string,
  handler: (event: TerminalExitPayload) => void,
): Promise<UnlistenFn> =>
  listen<TerminalExitPayload>('terminal_exit', (e) => {
    if (e.payload?.terminal_id === terminalId) handler(e.payload);
  });
