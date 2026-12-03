import { describe, expect, it } from 'vitest';
import {
  applyChangeSet,
  detectConflictsLive,
  makeMemoryVfs,
} from './apply';
import type { ChangeSet } from './types';

// 测试用确定性散列,避免依赖 crypto.subtle
const fakeHash = (s: string) => Promise.resolve(`h:${s}`);

const makeChangeSet = (files: { path: string; hash: string }[]): ChangeSet => ({
  id: 'cs-1',
  plan_id: 'plan-1',
  created_at_ms: 0,
  files: files.map((f) => ({ path: f.path, hash: f.hash, size: 0 })),
  status: 'open',
});

describe('detectConflictsLive', () => {
  it('当前内容与基线一致 → 无冲突', async () => {
    const vfs = makeMemoryVfs({ 'a.ts': 'hello' });
    const cs = makeChangeSet([{ path: 'a.ts', hash: 'h:hello' }]);
    const conflicts = await detectConflictsLive(cs, vfs, fakeHash);
    expect(conflicts).toHaveLength(0);
  });

  it('内容被改过 → 冲突', async () => {
    const vfs = makeMemoryVfs({ 'a.ts': 'changed' });
    const cs = makeChangeSet([{ path: 'a.ts', hash: 'h:hello' }]);
    const conflicts = await detectConflictsLive(cs, vfs, fakeHash);
    expect(conflicts).toHaveLength(1);
    expect(conflicts[0].reason).toContain('被修改');
  });

  it('文件消失 → 冲突', async () => {
    const vfs = makeMemoryVfs({});
    const cs = makeChangeSet([{ path: 'a.ts', hash: 'h:hello' }]);
    const conflicts = await detectConflictsLive(cs, vfs, fakeHash);
    expect(conflicts).toHaveLength(1);
    expect(conflicts[0].reason).toContain('不存在');
  });
});

describe('applyChangeSet', () => {
  it('无冲突时写入全部文件', async () => {
    const vfs = makeMemoryVfs({ 'a.ts': 'old-a', 'b.ts': 'old-b' });
    const cs = makeChangeSet([
      { path: 'a.ts', hash: 'h:old-a' },
      { path: 'b.ts', hash: 'h:old-b' },
    ]);
    const res = await applyChangeSet(
      cs,
      [
        { path: 'a.ts', content: 'new-a' },
        { path: 'b.ts', content: 'new-b' },
      ],
      vfs,
      fakeHash,
    );
    expect(res.applied).toBe(true);
    expect(vfs.snapshot()).toEqual({ 'a.ts': 'new-a', 'b.ts': 'new-b' });
  });

  it('有冲突时完全不写入(不部分落盘)', async () => {
    const vfs = makeMemoryVfs({ 'a.ts': 'old-a', 'b.ts': 'tampered' });
    const cs = makeChangeSet([
      { path: 'a.ts', hash: 'h:old-a' },
      { path: 'b.ts', hash: 'h:old-b' },
    ]);
    const res = await applyChangeSet(
      cs,
      [
        { path: 'a.ts', content: 'new-a' },
        { path: 'b.ts', content: 'new-b' },
      ],
      vfs,
      fakeHash,
    );
    expect(res.applied).toBe(false);
    expect(res.conflicts).toHaveLength(1);
    // 原封不动
    expect(vfs.snapshot()).toEqual({ 'a.ts': 'old-a', 'b.ts': 'tampered' });
  });

  it('声明文件但未给新内容 → 删除', async () => {
    const vfs = makeMemoryVfs({ 'a.ts': 'old-a' });
    const cs = makeChangeSet([{ path: 'a.ts', hash: 'h:old-a' }]);
    const res = await applyChangeSet(cs, [], vfs, fakeHash);
    expect(res.applied).toBe(true);
    expect(vfs.snapshot()).toEqual({});
  });

  it('写入中途失败 → 回滚已写文件', async () => {
    const vfs = makeMemoryVfs({ 'a.ts': 'old-a', 'b.ts': 'old-b' });
    const failingVfs = {
      ...vfs,
      put: (path: string, content: string) => {
        if (path === 'b.ts') return Promise.reject(new Error('disk full'));
        return vfs.put(path, content);
      },
    };
    const cs = makeChangeSet([
      { path: 'a.ts', hash: 'h:old-a' },
      { path: 'b.ts', hash: 'h:old-b' },
    ]);
    const res = await applyChangeSet(
      cs,
      [
        { path: 'a.ts', content: 'new-a' },
        { path: 'b.ts', content: 'new-b' },
      ],
      failingVfs,
      fakeHash,
    );
    expect(res.applied).toBe(false);
    expect(res.error).toContain('disk full');
    expect(res.rolledBack).toBe(1);
    // a.ts 已被回滚到 old-a,b.ts 未变
    expect(vfs.snapshot()).toEqual({ 'a.ts': 'old-a', 'b.ts': 'old-b' });
  });

  it('新建文件失败回滚时删除新建文件', async () => {
    const vfs = makeMemoryVfs({ 'b.ts': 'old-b' });
    let putCount = 0;
    const failingVfs = {
      ...vfs,
      put: (path: string, content: string) => {
        putCount += 1;
        if (path === 'b.ts') return Promise.reject(new Error('boom'));
        return vfs.put(path, content);
      },
    };
    const cs = makeChangeSet([
      { path: 'a.ts', hash: '' }, // 新建:基线散列为空
      { path: 'b.ts', hash: 'h:old-b' },
    ]);
    const res = await applyChangeSet(
      cs,
      [
        { path: 'a.ts', content: 'new-a' },
        { path: 'b.ts', content: 'new-b' },
      ],
      failingVfs,
      fakeHash,
    );
    void putCount;
    expect(res.applied).toBe(false);
    // a.ts 是新建的,回滚应删除它
    expect(vfs.snapshot()).toEqual({ 'b.ts': 'old-b' });
  });

  it('新建文件时基线散列为空且文件不存在 → 无冲突可写', async () => {
    const vfs = makeMemoryVfs({});
    const cs = makeChangeSet([{ path: 'a.ts', hash: '' }]);
    const res = await applyChangeSet(cs, [{ path: 'a.ts', content: 'new' }], vfs, fakeHash);
    expect(res.applied).toBe(true);
    expect(vfs.snapshot()['a.ts']).toBe('new');
  });
});
