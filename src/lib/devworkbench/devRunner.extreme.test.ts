//! 极端操作用例 —— 开发服务器就绪判定与按变更集回滚。
//!
//! 重点验证"绝不假装成功":探针永远失败时必须明确失败,不能因为等够了就报就绪。

import { describe, expect, it, vi } from 'vitest';
import { waitForDevServerReady } from './devRunner';
import { pickBackupsForChangeSet, rollbackChangeSet } from './rollback';
import type { FsBackup } from '../ipc/fs';
import type { ChangeSet } from './types';

const restoreMock = vi.fn();
const listMock = vi.fn();

vi.mock('../ipc/fs', () => ({
  fsBackupList: (...a: unknown[]) => listMock(...a),
  fsRestore: (...a: unknown[]) => restoreMock(...a),
}));

const mkTimer = () => {
  const q: Array<() => void> = [];
  return {
    timer: { set: (fn: () => void) => q.push(fn), clear: () => {} },
    flush: async (rounds = 200) => {
      for (let i = 0; i < rounds; i++) {
        while (q.length) q.shift()!();
        await Promise.resolve();
      }
    },
  };
};

describe('waitForDevServerReady 极端情况', () => {
  it('探针永远失败时必须返回失败(不允许"等够了就算就绪")', async () => {
    const { timer, flush } = mkTimer();
    const p = waitForDevServerReady(() => Promise.resolve({ ok: false }), 'u', {
      timer,
      timeoutMs: 10,
      intervalMs: 1,
      maxAttempts: 8,
    });
    await flush();
    const res = await p;
    expect(res.ok).toBe(false);
    expect(res.attempts).toBe(8);
    expect(res.elapsedMs).toBeGreaterThanOrEqual(0);
  });

  it('最后一次尝试成功仍算成功', async () => {
    let n = 0;
    const { timer, flush } = mkTimer();
    const p = waitForDevServerReady(
      () => {
        n += 1;
        return Promise.resolve({ ok: n >= 5 });
      },
      'u',
      { timer, intervalMs: 1, maxAttempts: 5 },
    );
    await flush();
    const res = await p;
    expect(res.ok).toBe(true);
    expect(res.attempts).toBe(5);
  });

  it('探针每次都抛异常也不中断,最终明确失败', async () => {
    const { timer, flush } = mkTimer();
    const p = waitForDevServerReady(() => Promise.reject(new Error('ECONNREFUSED')), 'u', {
      timer,
      timeoutMs: 5,
      intervalMs: 1,
      maxAttempts: 4,
    });
    await flush();
    const res = await p;
    expect(res.ok).toBe(false);
    expect(res.reason).toContain('ECONNREFUSED');
  });

  it('maxAttempts=1 时只探测一次', async () => {
    const fn = vi.fn(() => Promise.resolve({ ok: false }));
    const { timer, flush } = mkTimer();
    const p = waitForDevServerReady(fn, 'u', { timer, maxAttempts: 1, intervalMs: 1 });
    await flush();
    await p;
    expect(fn).toHaveBeenCalledTimes(1);
  });

  it('超时时间为 0 时立刻结束,不空转', async () => {
    const fn = vi.fn(() => Promise.resolve({ ok: false }));
    const { timer, flush } = mkTimer();
    const p = waitForDevServerReady(fn, 'u', { timer, timeoutMs: 0, intervalMs: 1 });
    await flush();
    const res = await p;
    expect(res.ok).toBe(false);
    expect(fn.mock.calls.length).toBeLessThanOrEqual(2);
  });
});

const cs = (over: Partial<ChangeSet> = {}): ChangeSet => ({
  id: 'cs-1',
  plan_id: 'p',
  created_at_ms: 1000,
  files: [],
  status: 'applied',
  ...over,
});

const backup = (over: Partial<FsBackup>): FsBackup => ({
  id: 'b',
  rel: 'a.ts',
  created: new Date(2000).toISOString(),
  bytes: 1,
  existed: true,
  session_id: 's',
  folder_id: null,
  ...over,
});

describe('rollback 极端情况', () => {
  it('保存 1000 条备份时只挑变更集之后的', () => {
    const list = Array.from({ length: 1000 }, (_, i) =>
      backup({ id: `b${i}`, created: new Date(2000 + i).toISOString() }),
    );
    // 变更集发生在 2500ms:前 500 条更早,后 500 条属于本次改动
    const picked = pickBackupsForChangeSet(list, cs({ created_at_ms: 2500 }));
    expect(picked).toHaveLength(500);
    expect(picked[0].id).toBe('b500');
    expect(picked[picked.length - 1].id).toBe('b999');
  });

  it('全部备份都在变更集之前时提示无可回滚内容', async () => {
    listMock.mockResolvedValue([backup({ created: new Date(0).toISOString() })]);
    const res = await rollbackChangeSet(cs(), 's');
    expect(res.restored).toBe(0);
    expect(res.note).toBeTruthy();
  });

  it('200 条备份全部还原失败时逐条记录,不抛错', async () => {
    const list = Array.from({ length: 200 }, (_, i) =>
      backup({ id: `b${i}`, created: new Date(2000 + i).toISOString() }),
    );
    listMock.mockResolvedValue(list);
    restoreMock.mockReset();
    restoreMock.mockRejectedValue(new Error('locked'));
    const res = await rollbackChangeSet(cs(), 's');
    expect(res.restored).toBe(0);
    expect(res.failed).toHaveLength(200);
  });

  it('sessionId 为 null 时不因列表异常而抛错', async () => {
    listMock.mockRejectedValue(new Error('db down'));
    const res = await rollbackChangeSet(cs(), null);
    expect(res.restored).toBe(0);
    expect(res.failed).toHaveLength(0);
  });
});
