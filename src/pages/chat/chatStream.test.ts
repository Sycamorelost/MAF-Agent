import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useSubagentsStore } from '../../stores/subagents';
import { useToolActivityStore } from '../../stores/toolActivity';
import { createStreamChunks } from './chatStream';

function handlers() {
  return {
    pushStreamDelta: vi.fn(),
    pushStreamReasoning: vi.fn(),
    setStreamReasoningTokens: vi.fn(),
    setStreamPhase: vi.fn(),
  };
}

describe('chatStream subagent chunks', () => {
  beforeEach(() => {
    useSubagentsStore.getState().clear('s1');
    useToolActivityStore.getState().clear('s1');
  });

  it('更新任务树但不污染正文与工具活动条', () => {
    const h = handlers();
    const chunks = createStreamChunks('s1', h);
    chunks.onChunk({
      type: 'subagent',
      event: {
        task_id: 'a1',
        parent_id: null,
        role: 'worker',
        title: '实现功能',
        status: 'running',
        depth: 1,
        current_action: '编辑源码',
        elapsed_ms: 1000,
        receipt: null,
      },
    });
    expect(useSubagentsStore.getState().bySession.s1?.a1.title).toBe('实现功能');
    expect(h.pushStreamDelta).not.toHaveBeenCalled();
    expect(useToolActivityStore.getState().bySession.s1).toBeUndefined();
  });
});
