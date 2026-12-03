import { describe, expect, it } from 'vitest';
import {
  detectConflicts,
  normalizePath,
  plannedPaths,
  topoSortTasks,
  validatePlan,
  type ChangeSet,
  type DevTask,
} from './types';

const task = (id: string, deps: string[] = [], files: string[] = []): DevTask => ({
  id,
  title: `任务 ${id}`,
  files,
  depends_on: deps,
  acceptance: ['通过校验'],
  status: 'planned',
});

const cs = (files: { path: string; hash: string }[]): ChangeSet => ({
  id: 'cs-1',
  plan_id: 'p-1',
  created_at_ms: 0,
  files: files.map((f) => ({ ...f, size: 10 })),
  status: 'open',
});

describe('ChangeSet 冲突检测', () => {
  it('散列一致时无冲突', () => {
    const c = cs([{ path: 'a.ts', hash: 'h1' }]);
    expect(detectConflicts(c, { 'a.ts': 'h1' })).toHaveLength(0);
  });

  it('散列变化报告冲突', () => {
    const c = cs([{ path: 'a.ts', hash: 'h1' }]);
    const r = detectConflicts(c, { 'a.ts': 'h2' });
    expect(r).toHaveLength(1);
    expect(r[0].reason).toContain('被修改');
  });

  it('文件消失报告不存在', () => {
    const c = cs([{ path: 'gone.ts', hash: 'h1' }]);
    const r = detectConflicts(c, {});
    expect(r[0].reason).toContain('不存在');
  });

  it('多文件混合:只报冲突项', () => {
    const c = cs([
      { path: 'ok.ts', hash: 'h1' },
      { path: 'bad.ts', hash: 'h1' },
    ]);
    const r = detectConflicts(c, { 'ok.ts': 'h1', 'bad.ts': 'zzz' });
    expect(r).toHaveLength(1);
    expect(r[0].path).toBe('bad.ts');
  });
});

describe('任务拓扑排序', () => {
  it('按依赖顺序输出', () => {
    const { order } = topoSortTasks([task('c', ['b']), task('a'), task('b', ['a'])]);
    expect(order.map((t) => t.id)).toEqual(['a', 'b', 'c']);
  });

  it('检测依赖环', () => {
    const { cycle } = topoSortTasks([task('a', ['b']), task('b', ['a'])]);
    expect(cycle.length).toBeGreaterThan(0);
  });

  it('检测悬空依赖', () => {
    const { dangling } = topoSortTasks([task('a', ['nope'])]);
    expect(dangling).toEqual(['a → nope']);
  });

  it('无依赖时保留全部任务', () => {
    const { order } = topoSortTasks([task('a'), task('b')]);
    expect(order).toHaveLength(2);
  });
});

describe('计划校验', () => {
  it('空目标与空任务报错', () => {
    const problems = validatePlan({ goal: '', constraints: [], out_of_scope: [], tasks: [] });
    expect(problems.some((p) => p.includes('缺少目标'))).toBe(true);
    expect(problems.some((p) => p.includes('没有任何任务'))).toBe(true);
  });

  it('缺验收标准报错', () => {
    const t = { ...task('a'), acceptance: [] };
    const problems = validatePlan({ goal: 'g', constraints: [], out_of_scope: [], tasks: [t] });
    expect(problems.some((p) => p.includes('缺少验收标准'))).toBe(true);
  });

  it('环依赖被校验拦截', () => {
    const problems = validatePlan({
      goal: 'g',
      constraints: [],
      out_of_scope: [],
      tasks: [task('a', ['b']), task('b', ['a'])],
    });
    expect(problems.some((p) => p.includes('存在环'))).toBe(true);
  });

  it('合法计划无问题', () => {
    const problems = validatePlan({
      goal: '实现登录',
      constraints: ['不改数据库'],
      out_of_scope: ['支付'],
      tasks: [task('a', [], ['src/a.ts']), task('b', ['a'], ['src/b.ts'])],
    });
    expect(problems).toEqual([]);
  });
});

describe('plannedPaths', () => {
  it('去重并归一化路径', () => {
    const paths = plannedPaths({
      goal: 'g',
      constraints: [],
      out_of_scope: [],
      tasks: [task('a', [], ['src\\A.ts', './src/a.ts']), task('b', [], ['src/b.ts'])],
    });
    expect(paths).toEqual(['src/a.ts', 'src/b.ts']);
  });
});

describe('normalizePath', () => {
  it('统一斜杠与小写,去掉 ./ 前缀', () => {
    expect(normalizePath('.\\Src\\App.tsx')).toBe('src/app.tsx');
  });
});
