import { beforeEach, describe, expect, it } from 'vitest';
import type { SubagentEvent } from '../lib/ipc';
import { useSubagentsStore } from './subagents';

function event(patch: Partial<SubagentEvent> = {}): SubagentEvent {
  return {
    task_id: 'task-1',
    parent_id: null,
    role: 'explorer',
    title: '定位改动点',
    status: 'running',
    depth: 1,
    current_action: '读取源码',
    elapsed_ms: 1000,
    receipt: null,
    ...patch,
  };
}

describe('subagents store', () => {
  beforeEach(() => useSubagentsStore.getState().clear('s1'));

  it('重复快照幂等更新,并按首次出现顺序保留多个任务', () => {
    const store = useSubagentsStore.getState();
    store.upsert('s1', event());
    store.upsert('s1', event({ task_id: 'task-2', title: '审查方案', depth: 2 }));
    store.upsert('s1', event({ status: 'completed', elapsed_ms: 2000 }));
    const tasks = Object.values(useSubagentsStore.getState().bySession.s1!);
    expect(tasks).toHaveLength(2);
    expect(tasks[0].status).toBe('completed');
    expect(tasks[0].firstSeen).toBeLessThan(tasks[1].firstSeen);
  });

  it('只记录动作变化,历史最多保留 50 条', () => {
    const store = useSubagentsStore.getState();
    store.upsert('s1', event({ current_action: 'a' }));
    store.upsert('s1', event({ current_action: 'a' }));
    for (let i = 0; i < 55; i += 1) {
      store.upsert('s1', event({ current_action: `step-${i}` }));
    }
    const task = useSubagentsStore.getState().bySession.s1!['task-1'];
    expect(task.history).toHaveLength(50);
    expect(task.history.at(-1)).toBe('step-54');
  });

  it('清空只影响目标会话', () => {
    const store = useSubagentsStore.getState();
    store.upsert('s1', event());
    store.upsert('s2', event());
    store.clear('s1');
    expect(useSubagentsStore.getState().bySession.s1).toBeUndefined();
    expect(useSubagentsStore.getState().bySession.s2).toBeDefined();
  });
});
