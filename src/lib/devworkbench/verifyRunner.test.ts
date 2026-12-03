//! 验证执行器冻结测试(全部走注入的假 IPC,不启动真实进程)。
//! 关键不变量:退出码 0 才算通过;非 0/超时/启动失败都必须判失败并留下失败摘要。

import { describe, expect, it, vi } from 'vitest';
import { runVerifyCommand, toFailureDigest, toVerifyStep, VERIFY_ID_PREFIX } from './verifyRunner';
import type { DevServerStatus } from '../ipc/devserver';

const statusOf = (over: Partial<DevServerStatus> = {}): DevServerStatus => ({
  id: 'x',
  cwd: 'D:/repo',
  command: 'pnpm run test',
  expected_port: null,
  pid: 1,
  running: true,
  exit_code: null,
  started_at_ms: 0,
  tail: [],
  ...over,
});

describe('runVerifyCommand', () => {
  it('退出码 0 → passed,并回收记录', async () => {
    const start = vi.fn().mockResolvedValue(statusOf());
    const status = vi.fn().mockResolvedValue(statusOf({ running: false, exit_code: 0, tail: ['ok'] }));
    const stop = vi.fn().mockResolvedValue(undefined);
    const r = await runVerifyCommand({
      key: 'test',
      cwd: 'D:/repo',
      command: 'pnpm run test',
      intervalMs: 0,
      start,
      status,
      stop,
      now: () => 1000,
    });
    expect(r.status).toBe('passed');
    expect(r.exitCode).toBe(0);
    expect(start.mock.calls[0][0].startsWith(VERIFY_ID_PREFIX)).toBe(true);
    expect(stop).toHaveBeenCalledTimes(1);
  });

  it('退出码非 0 → failed,失败摘要带命令与退出码', async () => {
    const status = vi.fn().mockResolvedValue(
      statusOf({ running: false, exit_code: 2, tail: ['FAIL src/a.test.ts', 'AssertionError: x'] }),
    );
    const r = await runVerifyCommand({
      key: 'test',
      cwd: 'D:/repo',
      command: 'pnpm run test',
      intervalMs: 0,
      start: vi.fn().mockResolvedValue(statusOf()),
      status,
      stop: vi.fn().mockResolvedValue(undefined),
      now: () => 1000,
    });
    expect(r.status).toBe('failed');
    const d = toFailureDigest('pnpm run test', r);
    expect(d.command).toBe('pnpm run test');
    expect(d.exit_code).toBe(2);
    expect(d.excerpt).toContain('AssertionError');
  });

  it('超时 → failed 且标记 timedOut(不把"还在跑"当成功)', async () => {
    let t = 0;
    const stop = vi.fn().mockResolvedValue(undefined);
    const r = await runVerifyCommand({
      key: 'build',
      cwd: 'D:/repo',
      command: 'pnpm run build',
      timeoutMs: 10,
      intervalMs: 0,
      start: vi.fn().mockResolvedValue(statusOf()),
      status: vi.fn().mockResolvedValue(statusOf({ running: true })),
      stop,
      now: () => {
        t += 100;
        return t;
      },
    });
    expect(r.status).toBe('failed');
    expect(r.timedOut).toBe(true);
    expect(stop).toHaveBeenCalled();
  });

  it('启动失败 → failed 且退出码为空', async () => {
    const r = await runVerifyCommand({
      key: 'lint',
      cwd: 'D:/repo',
      command: 'nope',
      intervalMs: 0,
      start: vi.fn().mockRejectedValue(new Error('启动开发服务器失败: not found')),
      status: vi.fn(),
      stop: vi.fn().mockResolvedValue(undefined),
      now: () => 0,
    });
    expect(r.status).toBe('failed');
    expect(r.exitCode).toBeNull();
    expect(toFailureDigest('nope', r).excerpt).toContain('not found');
  });
});

describe('toVerifyStep', () => {
  it('通过时 executed=true 且无 detail', () => {
    const s = toVerifyStep(
      { key: 'test', label: '单元测试' },
      { status: 'passed', exitCode: 0, timedOut: false, durationMs: 1200, tail: [] },
    );
    expect(s).toMatchObject({ key: 'test', status: 'passed', executed: true, duration_ms: 1200 });
    expect(s.detail).toBeUndefined();
  });

  it('失败时带上有界 detail', () => {
    const s = toVerifyStep(
      { key: 'test', label: '单元测试' },
      { status: 'failed', exitCode: 1, timedOut: false, durationMs: 10, tail: ['boom'] },
    );
    expect(s.status).toBe('failed');
    expect(s.detail).toContain('boom');
  });
});
