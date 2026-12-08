// @vitest-environment jsdom
import { act, useState } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type {
  DecisionEventPayload,
  DecisionRecord,
  DecisionRequest,
  DecisionSubmitResult,
} from '../../lib/ipc/decision';

const mocks = vi.hoisted(() => ({
  decisionPending: vi.fn(),
  decisionRecent: vi.fn(),
  decisionSubmit: vi.fn(),
  decisionAuto: vi.fn(),
  decisionCancel: vi.fn(),
  decisionGetPolicy: vi.fn(),
  decisionSetPolicy: vi.fn(),
  onDecisionEvent: vi.fn(),
}));

vi.mock('../../lib/ipc/decision', () => mocks);

import { useDecisionState, type DecisionState } from './useDecisionState';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let container: HTMLDivElement;
let root: Root;
let latest: DecisionState;
let emit: (payload: DecisionEventPayload) => void;
let setSession: (sid: string) => void;
const callbacks: Record<string, (payload: DecisionEventPayload) => void> = {};

function req(id = 'd-1'): DecisionRequest {
  return {
    decision_id: id,
    session_id: 's-1',
    branch_id: 'main',
    run_id: 'r-1',
    tool_call_id: 't-1',
    topic: '技术方案',
    stage: 'planning',
    source: 'model',
    questions: [],
    created: '2026-01-01T00:00:00+08:00',
  };
}

function rec(id = 'd-1'): DecisionRecord {
  return {
    ...req(id),
    answers: [],
    note: '',
    status: 'resolved',
    resolution: 'user',
    summary: '已按你的决策继续',
    resolved: '2026-01-01T00:01:00+08:00',
  };
}

const ok = (over: Partial<DecisionSubmitResult> = {}): DecisionSubmitResult => ({
  live: true,
  status: 'resolved',
  summary: 'ok',
  resume_text: null,
  ...over,
});

const flush = () =>
  Promise.resolve()
    .then(() => Promise.resolve())
    .then(() => Promise.resolve())
    .then(() => Promise.resolve());

function Harness() {
  const [sid, setSid] = useState('s-1');
  setSession = setSid;
  latest = useDecisionState(sid);
  return null;
}

beforeEach(async () => {
  vi.clearAllMocks();
  for (const k of Object.keys(callbacks)) delete callbacks[k];
  mocks.onDecisionEvent.mockImplementation((sid: string, cb: typeof emit) => {
    callbacks[sid] = cb;
    emit = cb;
    return Promise.resolve(() => {});
  });
  mocks.decisionPending.mockResolvedValue([req()]);
  mocks.decisionRecent.mockResolvedValue([]);
  mocks.decisionSubmit.mockResolvedValue(ok());
  mocks.decisionAuto.mockResolvedValue(ok());
  mocks.decisionCancel.mockResolvedValue(undefined);
  mocks.decisionGetPolicy.mockResolvedValue({ global: 'smart', session: null });
  mocks.decisionSetPolicy.mockResolvedValue(undefined);
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
  act(() => {
    root.render(<Harness />);
  });
  await act(flush);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

describe('useDecisionState', () => {
  it('loads pending decisions and recent summaries on mount', () => {
    expect(mocks.decisionPending).toHaveBeenCalledWith('s-1', 'main');
    expect(mocks.decisionRecent).toHaveBeenCalledWith('s-1', 3, 'main');
    expect(latest.pending).toHaveLength(1);
    expect(latest.loading).toBe(false);
  });

  it('dedupes pending events and converges on resolved events', () => {
    act(() => {
      emit({ kind: 'pending', request: req(), record: null });
      emit({ kind: 'pending', request: req(), record: null });
    });
    expect(latest.pending).toHaveLength(1);

    act(() => {
      emit({ kind: 'resolved', request: req('d-2'), record: rec('d-2') });
    });
    expect(latest.pending).toHaveLength(1);
    expect(latest.recent[0].decision_id).toBe('d-2');

    act(() => {
      emit({ kind: 'resolved', request: req('d-1'), record: rec('d-1') });
    });
    expect(latest.pending).toHaveLength(0);
    expect(latest.recent.map((r) => r.decision_id)).toEqual(['d-1', 'd-2']);
  });

  it('keeps an error and rethrows when submit fails', async () => {
    mocks.decisionSubmit.mockRejectedValueOnce(new Error('后端不可用'));
    await act(async () => {
      await expect(latest.submit('d-1', [], '')).rejects.toThrow('后端不可用');
    });
    expect(latest.error).toContain('后端不可用');
    // 待决策仍在,用户可重试
    expect(latest.pending).toHaveLength(1);
  });

  it('removes the pending card after a successful submit', async () => {
    mocks.decisionPending.mockResolvedValue([]);
    let result: DecisionSubmitResult | undefined;
    await act(async () => {
      result = await latest.submit('d-1', [], '补充');
    });
    await act(flush);
    expect(result?.live).toBe(true);
    expect(mocks.decisionSubmit).toHaveBeenCalledWith('d-1', [], '补充', 's-1');
    expect(latest.pending).toHaveLength(0);
  });

  it('passes task/session scope to auto and cancels by id', async () => {
    mocks.decisionPending.mockResolvedValue([]);
    await act(async () => {
      await latest.auto('d-1', 'task');
    });
    expect(mocks.decisionAuto).toHaveBeenCalledWith('s-1', 'd-1', 'task');
    await act(async () => {
      await latest.cancel('d-1');
    });
    await act(flush);
    expect(mocks.decisionCancel).toHaveBeenCalledWith('d-1', 's-1');
    expect(latest.pending).toHaveLength(0);
  });

  it('drops late events from the previous session after switching', async () => {
    expect(latest.pending).toHaveLength(1);
    act(() => setSession('s-2'));
    await act(flush);
    // 新会话只认自己的决策:mock 仍返回 s-1 的请求,渲染层必须过滤掉
    expect(latest.pending).toHaveLength(0);

    // 旧会话监听尚未解除时的迟到事件,不能写进新会话状态
    act(() => {
      callbacks['s-1']({ kind: 'pending', request: req('d-late'), record: null });
    });
    expect(latest.pending).toHaveLength(0);
  });

  it('drops decisions that belong to another branch of the same session', () => {
    const other = { ...req('d-branch'), branch_id: 'b2' };
    act(() => {
      emit({ kind: 'pending', request: other, record: null });
    });
    // 同会话其他分支的卡片不得出现在当前分支
    expect(latest.pending.map((p) => p.decision_id)).toEqual(['d-1']);

    act(() => {
      emit({ kind: 'resolved', request: other, record: { ...rec('d-branch'), branch_id: 'b2' } });
    });
    expect(latest.recent).toHaveLength(0);
  });

  it('reflects session/global auto policy and can restore asking', async () => {
    expect(latest.sessionAuto).toBe(false);
    mocks.decisionGetPolicy.mockResolvedValue({ global: 'smart', session: 'auto' });
    await act(async () => {
      await latest.refresh();
    });
    await act(flush);
    expect(latest.sessionAuto).toBe(true);

    mocks.decisionGetPolicy.mockResolvedValue({ global: 'smart', session: null });
    await act(async () => {
      await latest.restoreAsk();
    });
    await act(flush);
    expect(mocks.decisionSetPolicy).toHaveBeenCalledWith('smart', 's-1');
    expect(latest.sessionAuto).toBe(false);
  });
});
