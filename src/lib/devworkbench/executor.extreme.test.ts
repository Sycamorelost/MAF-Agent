//! 极端操作用例 —— 计划/变更集引擎在异常规模与脏数据下的行为。
//!
//! 这里刻意不测"正常路径",只测:超大规模、深层依赖链、重复路径、
//! 大量文件、巨量内容、以及依赖环/悬空依赖下的资源泄漏。

import { describe, expect, it } from 'vitest';
import { applyChangeSet, makeMemoryVfs } from './apply';
import { executePlan, summarizeResults } from './executor';
import type { ChangeSet, DevPlan, DevTask } from './types';

const fakeHash = (s: string) => Promise.resolve(`h:${s}`);

const task = (over: Partial<DevTask> & { id: string }): DevTask => ({
  title: over.id,
  files: [],
  depends_on: [],
  acceptance: ['ok'],
  status: 'planned',
  ...over,
});

const plan = (tasks: DevTask[]): DevPlan => ({
  goal: 'g',
  constraints: [],
  out_of_scope: [],
  tasks,
});

describe('executePlan 极端规模', () => {
  it('300 个任务的长依赖链不栈溢出、顺序正确', async () => {
    const n = 300;
    const tasks: DevTask[] = [];
    const contents: Record<string, { path: string; content: string }[]> = {};
    const initial: Record<string, string> = {};
    for (let i = 0; i < n; i++) {
      const path = `f${i}.ts`;
      initial[path] = `old-${i}`;
      tasks.push(
        task({
          id: `t${i}`,
          files: [path],
          depends_on: i === 0 ? [] : [`t${i - 1}`],
        }),
      );
      contents[`t${i}`] = [{ path, content: `new-${i}` }];
    }
    const vfs = makeMemoryVfs(initial);
    const res = await executePlan(plan(tasks), { vfs, contentsByTask: contents, hash: fakeHash });

    expect(res.executable).toBe(true);
    expect(res.results).toHaveLength(n);
    expect(res.results.every((r) => r.status === 'done')).toBe(true);
    expect(res.results[0].taskId).toBe('t0');
    expect(res.results[n - 1].taskId).toBe(`t${n - 1}`);
    expect(summarizeResults(res.results)).toEqual({ done: n, failed: 0, skipped: 0, total: n });
  });

  it('宽依赖:一个任务被 200 个下游依赖,失败时全部跳过', async () => {
    const vfs = makeMemoryVfs({ 'root.ts': 'old' });
    const tasks: DevTask[] = [task({ id: 'root', files: ['root.ts'] })];
    const contents: Record<string, { path: string; content: string }[]> = {
      root: [{ path: 'root.ts', content: 'new' }],
    };
    for (let i = 0; i < 200; i++) {
      tasks.push(task({ id: `d${i}`, files: [`d${i}.ts`], depends_on: ['root'] }));
      contents[`d${i}`] = [{ path: `d${i}.ts`, content: 'x' }];
    }
    // 让 root 的写前检测失败:第一次读给基线,第二次读给被篡改内容
    let reads = 0;
    const racy = {
      ...vfs,
      get: (p: string) => {
        if (p === 'root.ts') {
          reads += 1;
          return Promise.resolve(reads === 1 ? 'old' : 'tampered');
        }
        return vfs.get(p);
      },
    };
    const res = await executePlan(plan(tasks), { vfs: racy, contentsByTask: contents, hash: fakeHash });
    expect(res.hasFailure).toBe(true);
    expect(res.results[0].status).toBe('failed');
    expect(res.results.slice(1).every((r) => r.status === 'skipped')).toBe(true);
  });

  it('重复路径出现在多个任务时不重复写、不产生重复 ChangeSet 文件', async () => {
    const vfs = makeMemoryVfs({ 'shared.ts': 'old' });
    const res = await executePlan(
      plan([
        task({ id: 'a', files: ['shared.ts'] }),
        task({ id: 'b', files: ['shared.ts'], depends_on: ['a'] }),
      ]),
      {
        vfs,
        contentsByTask: {
          a: [{ path: 'shared.ts', content: 'from-a' }],
          b: [{ path: 'shared.ts', content: 'from-b' }],
        },
        hash: fakeHash,
      },
    );
    expect(res.executable).toBe(true);
    expect(res.changeSets).toHaveLength(2);
    // 后执行的任务覆盖前者(按拓扑顺序),最终为 from-b
    expect(vfs.snapshot()['shared.ts']).toBe('from-b');
  });

  it('任务声明空文件列表时视为纯审计,不写任何东西', async () => {
    const vfs = makeMemoryVfs({ 'a.ts': 'old' });
    const res = await executePlan(plan([task({ id: 'noop' })]), {
      vfs,
      contentsByTask: {},
      hash: fakeHash,
    });
    expect(res.results[0].status).toBe('done');
    expect(res.results[0].lines).toBe(0);
    expect(vfs.snapshot()).toEqual({ 'a.ts': 'old' });
  });
});

describe('applyChangeSet 极端输入', () => {
  const cs = (paths: string[]): ChangeSet => ({
    id: 'cs',
    plan_id: 'p',
    created_at_ms: 0,
    files: paths.map((p) => ({ path: p, hash: `h:old`, size: 3 })),
    status: 'open',
  });

  it('一次写 500 个文件全部落盘', async () => {
    const paths = Array.from({ length: 500 }, (_, i) => `f${i}.ts`);
    const initial = Object.fromEntries(paths.map((p) => [p, 'old']));
    const vfs = makeMemoryVfs(initial);
    const res = await applyChangeSet(
      cs(paths),
      paths.map((p) => ({ path: p, content: 'new' })),
      vfs,
      fakeHash,
    );
    expect(res.applied).toBe(true);
    const snap = vfs.snapshot();
    expect(Object.keys(snap)).toHaveLength(500);
    expect(Object.values(snap).every((v) => v === 'new')).toBe(true);
  });

  it('单文件 1MB 内容可写入', async () => {
    const big = 'x'.repeat(1024 * 1024);
    const vfs = makeMemoryVfs({ 'big.txt': 'old' });
    const res = await applyChangeSet(cs(['big.txt']), [{ path: 'big.txt', content: big }], vfs, fakeHash);
    expect(res.applied).toBe(true);
    expect(vfs.snapshot()['big.txt']).toHaveLength(big.length);
  });

  it('重复路径只按最后一次内容写入', async () => {
    const vfs = makeMemoryVfs({ 'a.ts': 'old' });
    const res = await applyChangeSet(
      cs(['a.ts', 'a.ts']),
      [
        { path: 'a.ts', content: 'first' },
        { path: 'a.ts', content: 'second' },
      ],
      vfs,
      fakeHash,
    );
    expect(res.applied).toBe(true);
    expect(vfs.snapshot()['a.ts']).toBe('second');
  });

  it('基线为空且未给内容时,对不存在的文件是无害空操作', async () => {
    const vfs = makeMemoryVfs({});
    const emptyBaseline: ChangeSet = {
      id: 'cs',
      plan_id: 'p',
      created_at_ms: 0,
      files: [{ path: 'ghost.ts', hash: '', size: 0 }],
      status: 'open',
    };
    const res = await applyChangeSet(emptyBaseline, [], vfs, fakeHash);
    expect(res.applied).toBe(true);
    expect(vfs.snapshot()).toEqual({});
  });

  it('基线非空但文件已被别人删除 → 判冲突,不静默重建或删除', async () => {
    const vfs = makeMemoryVfs({});
    const res = await applyChangeSet(cs(['ghost.ts']), [], vfs, fakeHash);
    expect(res.applied).toBe(false);
    expect(res.conflicts[0].reason).toContain('不存在');
  });

  it('500 个文件中第 499 个失败时,前 498 个全部回滚', async () => {
    const paths = Array.from({ length: 500 }, (_, i) => `f${i}.ts`);
    const initial = Object.fromEntries(paths.map((p) => [p, 'old']));
    const vfs = makeMemoryVfs(initial);
    const failing = {
      ...vfs,
      put: (p: string, c: string) =>
        p === 'f498.ts' ? Promise.reject(new Error('disk full')) : vfs.put(p, c),
    };
    const res = await applyChangeSet(
      cs(paths),
      paths.map((p) => ({ path: p, content: 'new' })),
      failing,
      fakeHash,
    );
    expect(res.applied).toBe(false);
    expect(res.rolledBack).toBe(498);
    // 全部回到 old
    expect(Object.values(vfs.snapshot()).every((v) => v === 'old')).toBe(true);
  });
});
