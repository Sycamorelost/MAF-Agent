//! 开发服务器状态判定的冻结测试。

import { describe, expect, it } from 'vitest';
import {
  aggregateStatus,
  detectPortConflict,
  isInstallCommand,
  onlyDevServers,
  suggestPorts,
} from './devServerState';
import type { DevServerStatus } from '../ipc/devserver';

const srv = (over: Partial<DevServerStatus> = {}): DevServerStatus => ({
  id: 'dev-1',
  cwd: 'D:/repo',
  command: 'pnpm dev',
  expected_port: 5173,
  pid: 1,
  running: true,
  exit_code: null,
  started_at_ms: 0,
  tail: [],
  ...over,
});

describe('isInstallCommand', () => {
  it('识别各包管理器的安装命令', () => {
    expect(isInstallCommand('pnpm add react')).toBe(true);
    expect(isInstallCommand('npm install')).toBe(true);
    expect(isInstallCommand('npm ci')).toBe(true);
    expect(isInstallCommand('yarn add -D vite')).toBe(true);
    expect(isInstallCommand('pip install fastapi')).toBe(true);
    expect(isInstallCommand('cargo add serde')).toBe(true);
  });

  it('普通启动命令不误判', () => {
    expect(isInstallCommand('pnpm dev')).toBe(false);
    expect(isInstallCommand('pnpm run build')).toBe(false);
    expect(isInstallCommand('npm run dev -- --port 3000')).toBe(false);
  });
});

describe('detectPortConflict', () => {
  it('识别 EADDRINUSE 并带出端口', () => {
    expect(detectPortConflict(['Error: listen EADDRINUSE: address already in use :::5173'])).toEqual({
      conflict: true,
      port: 5173,
    });
  });

  it('只知道冲突但读不到端口时 port 为 null', () => {
    expect(detectPortConflict(['Error: EADDRINUSE'])).toEqual({ conflict: true, port: null });
  });

  it('无冲突时返回 false', () => {
    expect(detectPortConflict(['ready in 300ms'])).toEqual({ conflict: false, port: null });
  });
});

describe('onlyDevServers', () => {
  it('过滤验证步骤的临时记录', () => {
    const list = [srv(), srv({ id: 'verify:test:1' })];
    expect(onlyDevServers(list).map((s) => s.id)).toEqual(['dev-1']);
  });
});

describe('aggregateStatus', () => {
  it('无服务 → none', () => {
    expect(aggregateStatus([], {})).toBe('none');
  });

  it('全部退出 → down', () => {
    expect(aggregateStatus([srv({ running: false })], {})).toBe('down');
  });

  it('部分退出 → partial', () => {
    expect(aggregateStatus([srv(), srv({ id: 'dev-2', running: false })], {})).toBe('partial');
  });

  it('启动但探测失败 → partial(启动≠可用)', () => {
    expect(aggregateStatus([srv()], { 'dev-1': { checking: false, ok: false } })).toBe('partial');
  });

  it('全部在跑且探测通过 → ok', () => {
    expect(aggregateStatus([srv()], { 'dev-1': { checking: false, ok: true } })).toBe('ok');
  });
});

describe('suggestPorts', () => {
  it('排除冲突端口并给出最多 3 个候选', () => {
    expect(suggestPorts(5173)).toEqual([3000, 3001, 5000]);
  });

  it('优先使用实测空闲端口', () => {
    expect(suggestPorts(3000, [3000, 8080])).toEqual([8080]);
  });
});
