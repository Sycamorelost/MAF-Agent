// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { DecisionRecord, DecisionRequest } from '../../lib/ipc/decision';
import { ChatDock } from './ChatDock';
import { DecisionAutoNote, DecisionSummaryRow } from './DecisionNotices';
import type { DecisionState } from './useDecisionState';

// 待办条自身有 tauri 事件订阅,这里只验证「坞内互斥」的接线。
vi.mock('./ChatTodos', () => ({
  ChatTodos: ({ compact }: { compact?: boolean }) => (
    <div data-testid="todos" data-compact={compact ? '1' : '0'} />
  ),
}));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let container: HTMLDivElement;
let root: Root;

function req(over: Partial<DecisionRequest> = {}): DecisionRequest {
  return {
    decision_id: 'd-1',
    session_id: 's-1',
    branch_id: 'main',
    run_id: 'r-1',
    tool_call_id: 't-1',
    topic: '项目技术方案',
    stage: 'planning',
    source: 'model',
    questions: [],
    created: '2026-01-01T00:00:00+08:00',
    ...over,
  };
}

function rec(over: Partial<DecisionRecord> = {}): DecisionRecord {
  return {
    ...req(),
    answers: [],
    note: '',
    status: 'resolved',
    resolution: 'user',
    summary: '「项目技术方案」已按你的决策继续',
    resolved: '2026-01-01T00:01:00+08:00',
    ...over,
  };
}

function state(over: Partial<DecisionState> = {}): DecisionState {
  return {
    pending: [],
    recent: [],
    loading: false,
    error: null,
    sessionAuto: false,
    submit: vi.fn(),
    auto: vi.fn(),
    cancel: vi.fn(),
    restoreAsk: vi.fn().mockResolvedValue(undefined),
    refresh: vi.fn().mockResolvedValue(undefined),
    ...over,
  };
}

const flush = () =>
  Promise.resolve()
    .then(() => Promise.resolve())
    .then(() => Promise.resolve());

beforeEach(() => {
  localStorage.clear();
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

describe('ChatDock', () => {
  it('shows the decision card as the only main card and compacts todos', async () => {
    act(() => {
      root.render(
        <ChatDock
          sessionId="s-1"
          decision={state({ pending: [req()] })}
          onResume={vi.fn()}
          onNotice={vi.fn()}
        />,
      );
    });
    await act(flush);
    expect(container.querySelectorAll('.chat-decision')).toHaveLength(1);
    expect(container.querySelector('[data-testid="todos"]')?.getAttribute('data-compact')).toBe('1');
  });

  it('keeps todos as the main surface when there is no pending decision', async () => {
    act(() => {
      root.render(
        <ChatDock sessionId="s-1" decision={state()} onResume={vi.fn()} onNotice={vi.fn()} />,
      );
    });
    await act(flush);
    expect(container.querySelector('.chat-decision')).toBeNull();
    expect(container.querySelector('[data-testid="todos"]')?.getAttribute('data-compact')).toBe('0');
  });
});

describe('DecisionSummaryRow', () => {
  it('renders the latest resolved summary and can be dismissed', async () => {
    act(() => {
      root.render(<DecisionSummaryRow state={state({ recent: [rec()] })} />);
    });
    await act(flush);
    expect(container.textContent).toContain('你的决策');
    expect(container.textContent).toContain('已按你的决策继续');
    act(() => {
      container.querySelector<HTMLButtonElement>('.dec-summary-close')!.click();
    });
    await act(flush);
    expect(container.querySelector('.dec-summary-row')).toBeNull();
  });

  it('keeps a dismissed summary hidden after remount', async () => {
    act(() => {
      root.render(<DecisionSummaryRow state={state({ recent: [rec()] })} />);
    });
    await act(flush);
    act(() => {
      container.querySelector<HTMLButtonElement>('.dec-summary-close')!.click();
    });
    await act(flush);
    act(() => root.unmount());
    root = createRoot(container);
    act(() => {
      root.render(<DecisionSummaryRow state={state({ recent: [rec()] })} />);
    });
    await act(flush);
    expect(container.querySelector('.dec-summary-row')).toBeNull();
  });

  it('still shows the next decision after the previous one was dismissed', async () => {
    act(() => {
      root.render(<DecisionSummaryRow state={state({ recent: [rec()] })} />);
    });
    await act(flush);
    act(() => {
      container.querySelector<HTMLButtonElement>('.dec-summary-close')!.click();
    });
    await act(flush);
    act(() => {
      root.render(
        <DecisionSummaryRow
          state={state({ recent: [rec({ decision_id: 'd-2', topic: '交付范围' })] })}
        />,
      );
    });
    await act(flush);
    expect(container.querySelector('.dec-summary-row')).not.toBeNull();
  });

  it('renders nothing without a resolved record', async () => {
    act(() => {
      root.render(<DecisionSummaryRow state={state()} />);
    });
    await act(flush);
    expect(container.querySelector('.dec-summary-row')).toBeNull();
  });
});

describe('DecisionAutoNote', () => {
  it('appears only for auto policy and restores asking in one click', async () => {
    const s = state({ sessionAuto: true });
    act(() => {
      root.render(<DecisionAutoNote state={s} />);
    });
    await act(flush);
    expect(container.textContent).toContain('本会话自动决策');
    act(() => {
      container.querySelector<HTMLButtonElement>('.dec-inline-btn')!.click();
    });
    await act(flush);
    expect(s.restoreAsk).toHaveBeenCalledTimes(1);
  });

  it('renders nothing when asking is enabled', async () => {
    act(() => {
      root.render(<DecisionAutoNote state={state()} />);
    });
    await act(flush);
    expect(container.querySelector('.dec-inline-note')).toBeNull();
  });
});
