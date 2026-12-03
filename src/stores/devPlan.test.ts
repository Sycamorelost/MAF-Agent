import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { DevPlan } from '../lib/devworkbench/types';

const setPlanMock = vi.fn();
const getMock = vi.fn();
const putMock = vi.fn();
const delMock = vi.fn();

vi.mock('../lib/ipc/task', () => ({
  taskSetPlan: (...a: unknown[]) => setPlanMock(...a),
}));
// workbenchVfs 的语义:只有「文件不存在」返回 null,其余错误必须抛出
vi.mock('../lib/ipc/fs', () => ({
  fsReadSnapshot: async (...a: unknown[]) => {
    const text = await getMock(...a);
    return text == null ? null : { text: String(text), bytes: String(text).length };
  },
  fsWriteText: (...a: unknown[]) => putMock(...a),
  fsDelete: (...a: unknown[]) => delMock(...a),
}));

import { planToSteps, tasksForPath, useDevPlanStore } from './devPlan';

const plan = (): DevPlan => ({
  goal: '加一个健康检查端点',
  constraints: ['不改数据库'],
  out_of_scope: ['node_modules'],
  tasks: [
    {
      id: 't1',
      title: '新增 /health 路由',
      files: ['src/server/routes.ts'],
      depends_on: [],
      acceptance: ['GET /health 返回 200'],
      status: 'planned',
    },
    {
      id: 't2',
      title: '补测试',
      files: ['src/server/routes.test.ts'],
      depends_on: ['t1'],
      acceptance: ['测试通过'],
      status: 'planned',
      risk: '可能与现有快照冲突',
    },
  ],
});

describe('planToSteps', () => {
  it('把 DevPlan 任务映射为 task 步骤', () => {
    const steps = planToSteps(plan());
    expect(steps).toEqual([
      { id: 't1', title: '新增 /health 路由', status: 'pending' },
      { id: 't2', title: '补测试', status: 'pending' },
    ]);
  });

  it('done → completed,running → in_progress', () => {
    const p = plan();
    p.tasks[0].status = 'done';
    p.tasks[1].status = 'running';
    expect(planToSteps(p).map((s) => s.status)).toEqual(['completed', 'in_progress']);
  });
});

describe('tasksForPath', () => {
  it('按规范化路径找到覆盖任务', () => {
    expect(tasksForPath(plan(), './src/server/routes.ts').map((t) => t.id)).toEqual(['t1']);
    expect(tasksForPath(plan(), 'SRC\\server\\routes.ts').map((t) => t.id)).toEqual(['t1']);
  });

  it('无计划或未覆盖时返回空数组', () => {
    expect(tasksForPath(null, 'a.ts')).toEqual([]);
    expect(tasksForPath(plan(), 'other.ts')).toEqual([]);
  });
});

describe('devPlan store', () => {
  beforeEach(() => {
    setPlanMock.mockReset();
    setPlanMock.mockResolvedValue(undefined);
    getMock.mockReset();
    getMock.mockResolvedValue('export {}');
    putMock.mockReset();
    delMock.mockReset();
    useDevPlanStore.getState().clear();
  });

  it('setPlan 记录计划并给出校验问题', async () => {
    const bad = plan();
    bad.tasks[0].acceptance = [];
    await useDevPlanStore.getState().setPlan('s1', bad);
    const s = useDevPlanStore.getState();
    expect(s.plan?.goal).toBe(bad.goal);
    expect(s.sessionId).toBe('s1');
    expect(s.problems.join()).toContain('验收标准');
    expect(s.phase).toBe('draft');
  });

  it('计划不合法时 approve 被拒,不落基线', async () => {
    const bad = plan();
    bad.tasks[0].acceptance = [];
    await useDevPlanStore.getState().setPlan('s1', bad);
    const ok = await useDevPlanStore.getState().approve();
    expect(ok).toBe(false);
    expect(useDevPlanStore.getState().changeSet).toBeNull();
    expect(useDevPlanStore.getState().error).toBeTruthy();
  });

  it('approve 记录基线并把步骤写回 task', async () => {
    await useDevPlanStore.getState().setPlan('s1', plan(), 'task-1');
    const ok = await useDevPlanStore.getState().approve();
    expect(ok).toBe(true);
    const s = useDevPlanStore.getState();
    expect(s.phase).toBe('approved');
    expect(s.changeSet?.files.map((f) => f.path)).toEqual([
      'src/server/routes.ts',
      'src/server/routes.test.ts',
    ]);
    expect(setPlanMock).toHaveBeenCalledWith(
      'task-1',
      expect.arrayContaining([{ id: 't1', title: '新增 /health 路由', status: 'pending' }]),
    );
  });

  it('没有 taskId 时不写回任务,只落基线', async () => {
    await useDevPlanStore.getState().setPlan('s1', plan(), null);
    await useDevPlanStore.getState().approve();
    expect(setPlanMock).not.toHaveBeenCalled();
    expect(useDevPlanStore.getState().changeSet).not.toBeNull();
  });

  it('finalize 比对散列得出实际改动集', async () => {
    await useDevPlanStore.getState().setPlan('s1', plan(), null);
    // 基线阶段读到旧内容,收尾阶段读到新内容
    getMock.mockResolvedValueOnce('old-a').mockResolvedValueOnce('old-b');
    await useDevPlanStore.getState().approve();
    getMock.mockReset();
    getMock.mockResolvedValueOnce('new-a').mockResolvedValueOnce('old-b');
    await useDevPlanStore.getState().finalize();
    const s = useDevPlanStore.getState();
    expect(s.phase).toBe('done');
    expect(s.deltas.map((d) => d.path)).toEqual(['src/server/routes.ts']);
    expect(s.deltas[0].deleted).toBe(false);
  });

  it('文件被删除时 delta 标 deleted', async () => {
    await useDevPlanStore.getState().setPlan('s1', plan(), null);
    getMock.mockResolvedValueOnce('a').mockResolvedValueOnce('b');
    await useDevPlanStore.getState().approve();
    getMock.mockReset();
    // 文件已不存在:精确读取返回 null(不是异常)
    getMock.mockResolvedValue(null);
    await useDevPlanStore.getState().finalize();
    const s = useDevPlanStore.getState();
    expect(s.deltas.every((d) => d.deleted)).toBe(true);
  });

  it('clear 复位全部状态', async () => {
    await useDevPlanStore.getState().setPlan('s1', plan(), 'task-1');
    await useDevPlanStore.getState().approve();
    useDevPlanStore.getState().clear();
    const s = useDevPlanStore.getState();
    expect(s.plan).toBeNull();
    expect(s.changeSet).toBeNull();
    expect(s.phase).toBe('draft');
  });
});
