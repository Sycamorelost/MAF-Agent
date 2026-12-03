import { describe, expect, it } from 'vitest';
import { executePlan, summarizeResults } from './executor';
import { makeMemoryVfs } from './apply';
import type { DevPlan, DevTask } from './types';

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

describe('executePlan', () => {
  it('计划不合法时不执行任何写入', async () => {
    const vfs = makeMemoryVfs({ 'a.ts': 'old' });
    const res = await executePlan(plan([{ ...task({ id: 't1', files: ['a.ts'] }), acceptance: [] }]), {
      vfs,
      contentsByTask: { t1: [{ path: 'a.ts', content: 'new' }] },
      hash: fakeHash,
    });
    expect(res.executable).toBe(false);
    expect(res.results).toHaveLength(0);
    expect(vfs.snapshot()['a.ts']).toBe('old');
  });

  it('按依赖顺序执行,记录实际文件与行数', async () => {
    const vfs = makeMemoryVfs({ 'a.ts': 'old-a', 'b.ts': 'old-b' });
    const res = await executePlan(
      plan([
        task({ id: 't2', files: ['b.ts'], depends_on: ['t1'] }),
        task({ id: 't1', files: ['a.ts'] }),
      ]),
      {
        vfs,
        contentsByTask: {
          t1: [{ path: 'a.ts', content: 'l1\nl2' }],
          t2: [{ path: 'b.ts', content: 'x' }],
        },
        hash: fakeHash,
      },
    );
    expect(res.executable).toBe(true);
    expect(res.results.map((r) => r.taskId)).toEqual(['t1', 't2']);
    expect(res.results[0].lines).toBe(2);
    expect(res.results[0].files).toEqual(['a.ts']);
    expect(res.hasFailure).toBe(false);
    expect(vfs.snapshot()).toEqual({ 'a.ts': 'l1\nl2', 'b.ts': 'x' });
  });

  it('某任务写前冲突 → 该任务失败且下游跳过', async () => {
    const vfs = makeMemoryVfs({ 'a.ts': 'old-a', 'b.ts': 'old-b' });
    // 第一次 get(a.ts) 返回基线内容,之后返回被篡改内容,模拟"读数后被改"
    let aReads = 0;
    const racyVfs = {
      ...vfs,
      get: (p: string) => {
        if (p === 'a.ts') {
          aReads += 1;
          return Promise.resolve(aReads === 1 ? 'old-a' : 'tampered-a');
        }
        return vfs.get(p);
      },
    };
    const res = await executePlan(
      plan([
        task({ id: 't1', files: ['a.ts'] }),
        task({ id: 't2', files: ['b.ts'], depends_on: ['t1'] }),
      ]),
      {
        vfs: racyVfs,
        contentsByTask: {
          t1: [{ path: 'a.ts', content: 'new-a' }],
          t2: [{ path: 'b.ts', content: 'new-b' }],
        },
        hash: fakeHash,
      },
    );
    expect(res.executable).toBe(true);
    expect(res.hasFailure).toBe(true);
    expect(res.results[0].status).toBe('failed');
    expect(res.results[0].conflicts).toHaveLength(1);
    expect(res.results[1].status).toBe('skipped');
    expect(res.results[1].skippedReason).toContain('t1');
    // 冲突文件未被覆盖,下游文件也未写
    expect(vfs.snapshot()).toEqual({ 'a.ts': 'old-a', 'b.ts': 'old-b' });
  });

  it('没有新内容的文件按删除处理', async () => {
    const vfs = makeMemoryVfs({ 'a.ts': 'old-a' });
    const res = await executePlan(plan([task({ id: 't1', files: ['a.ts'] })]), {
      vfs,
      contentsByTask: {},
      hash: fakeHash,
    });
    expect(res.results[0].status).toBe('done');
    expect(vfs.snapshot()).toEqual({});
  });

  it('产出 ChangeSet 记录任务基线,可用于回滚', async () => {
    const vfs = makeMemoryVfs({ 'a.ts': 'old-a' });
    const res = await executePlan(plan([task({ id: 't1', files: ['a.ts'] })]), {
      vfs,
      contentsByTask: { t1: [{ path: 'a.ts', content: 'new' }] },
      hash: fakeHash,
    });
    expect(res.changeSets).toHaveLength(1);
    expect(res.changeSets[0].files[0]).toEqual({ path: 'a.ts', hash: 'h:old-a', size: 5 });
    expect(res.results[0].changeSetId).toBe(res.changeSets[0].id);
  });

  it('任务开始/结束回调按序触发', async () => {
    const events: string[] = [];
    const vfs = makeMemoryVfs({ 'a.ts': 'a' });
    await executePlan(plan([task({ id: 't1', files: ['a.ts'] })]), {
      vfs,
      contentsByTask: { t1: [{ path: 'a.ts', content: 'n' }] },
      hash: fakeHash,
      onTaskStart: (t) => events.push(`start:${t.id}`),
      onTaskDone: (r) => events.push(`done:${r.taskId}:${r.status}`),
    });
    expect(events).toEqual(['start:t1', 'done:t1:done']);
  });
});

describe('summarizeResults', () => {
  it('统计 done/failed/skipped', () => {
    const s = summarizeResults([
      { taskId: 'a', title: '', status: 'done', files: [], lines: 0, changeSetId: null },
      { taskId: 'b', title: '', status: 'failed', files: [], lines: 0, changeSetId: null },
      { taskId: 'c', title: '', status: 'skipped', files: [], lines: 0, changeSetId: null },
    ]);
    expect(s).toEqual({ done: 1, failed: 1, skipped: 1, total: 3 });
  });

  it('空结果全为 0', () => {
    expect(summarizeResults([])).toEqual({ done: 0, failed: 0, skipped: 0, total: 0 });
  });
});

describe('executePlan 不变量', () => {
  it('依赖环拒绝执行', async () => {
    const vfs = makeMemoryVfs({});
    const res = await executePlan(
      plan([
        task({ id: 'a', depends_on: ['b'] }),
        task({ id: 'b', depends_on: ['a'] }),
      ]),
      { vfs, contentsByTask: {}, hash: fakeHash },
    );
    expect(res.executable).toBe(false);
    expect(res.problems.join()).toContain('环');
  });

  it('悬空依赖拒绝执行', async () => {
    const vfs = makeMemoryVfs({});
    const res = await executePlan(plan([task({ id: 'a', depends_on: ['zzz'] })]), {
      vfs,
      contentsByTask: {},
      hash: fakeHash,
    });
    expect(res.executable).toBe(false);
    // validatePlan 已先拦下:报"任务依赖不存在",不再进入拓扑执行阶段
    expect(res.problems.join()).toContain('不存在');
  });

  it('不自动 commit/push:执行器只导出执行/汇总,无 git 副作用入口', async () => {
    const mod = await import('./executor');
    expect(Object.keys(mod).sort()).toEqual(
      ['createChangeSet', 'executePlan', 'summarizeResults'].sort(),
    );
  });
});
