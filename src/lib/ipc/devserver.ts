//! M5 开发服务器监管器 IPC 包装。

import { invoke } from '@tauri-apps/api/core';

export interface DevServerStatus {
  id: string;
  cwd: string;
  command: string;
  expected_port: number | null;
  pid: number | null;
  running: boolean;
  exit_code: number | null;
  started_at_ms: number;
  tail: string[];
}

export const devServerStart = (
  id: string,
  cwd: string,
  command: string,
  expectedPort?: number | null,
) =>
  invoke<DevServerStatus>('dev_server_start', {
    id,
    cwd,
    command,
    expectedPort: expectedPort ?? null,
  });

export const devServerStop = (id: string) =>
  invoke<void>('dev_server_stop', { id });

export const devServerStatus = (id: string, tailLines = 200) =>
  invoke<DevServerStatus>('dev_server_status', { id, tailLines });

export const devServerList = (tailLines = 50) =>
  invoke<DevServerStatus[]>('dev_server_list', { tailLines });
