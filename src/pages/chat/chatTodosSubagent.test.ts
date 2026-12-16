//! chatTodosSubagent 自动推进派生测试。

import { describe, it, expect } from 'vitest';
import { deriveAutoAdvance } from './chatTodosSubagent';
import type { SubagentTask } from '../../stores/subagents';
import type { TodoItem } from '../../lib/ipc/session';

function sub(task_id: string, status: SubagentTask['status']): SubagentTask {
  return {
    task_id,
    parent_id: null,
    role: 'worker',
    title: 't',
    status,
    depth: 0,
    current_action: null,
    elapsed_ms: 0,
    receipt: null,
    firstSeen: 0,
    history: [],
  };
}

function todo(id: string, status: string, subagent_id: string | null): TodoItem {
  return {
    id,
    content: `任务 ${id}`,
    status,
    priority: 'medium',
    task_id: null,
    subagent_id,
  };
}

describe('deriveAutoAdvance', () => {
  it('completed → todo 置 completed 并解绑', () => {
    const todos = [todo('a', 'in_progress', 'sa-1')];
    const out = deriveAutoAdvance(todos, [sub('sa-1', 'completed')]);
    expect(out[0].status).toBe('completed');
    expect(out[0].subagent_id).toBeNull();
  });

  it('failed / cancelled → todo 回退 pending 并解绑', () => {
    const todos = [todo('a', 'in_progress', 'sa-1')];
    for (const st of ['failed', 'cancelled'] as const) {
      const out = deriveAutoAdvance(todos, [sub('sa-1', st)]);
      expect(out[0].status).toBe('pending');
      expect(out[0].subagent_id).toBeNull();
    }
  });

  it('partial → todo 保持 in_progress 并解绑', () => {
    const todos = [todo('a', 'in_progress', 'sa-1')];
    const out = deriveAutoAdvance(todos, [sub('sa-1', 'partial')]);
    expect(out[0].status).toBe('in_progress');
    expect(out[0].subagent_id).toBeNull();
  });

  it('非终态子代理不触发改动', () => {
    const todos = [todo('a', 'in_progress', 'sa-1')];
    const out = deriveAutoAdvance(todos, [sub('sa-1', 'running' as const)]);
    expect(out[0].status).toBe('in_progress');
    expect(out[0].subagent_id).toBe('sa-1');
  });

  it('只影响绑定的 todo,其他行不动', () => {
    const todos = [todo('a', 'in_progress', 'sa-1'), todo('b', 'pending', null), todo('c', 'in_progress', 'sa-2')];
    const out = deriveAutoAdvance(todos, [sub('sa-1', 'completed')]);
    expect(out[0].status).toBe('completed');
    expect(out[1].status).toBe('pending');
    expect(out[2].status).toBe('in_progress');
    expect(out[2].subagent_id).toBe('sa-2');
  });

  it('多个终态子代理同时结算', () => {
    const todos = [todo('a', 'in_progress', 'sa-1'), todo('b', 'in_progress', 'sa-2')];
    const out = deriveAutoAdvance(todos, [sub('sa-1', 'completed'), sub('sa-2', 'failed')]);
    expect(out[0].status).toBe('completed');
    expect(out[1].status).toBe('pending');
  });
});
