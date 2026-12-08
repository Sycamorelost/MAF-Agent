// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { DecisionRecord, DecisionRequest } from '../../lib/ipc/decision';
import { DecisionPrompt } from './DecisionPrompt';
import type { DecisionState } from './useDecisionState';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let container: HTMLDivElement;
let root: Root;
let state: DecisionState;

function req(over: Partial<DecisionRequest> = {}): DecisionRequest {
  return {
    decision_id: 'd-1',
    session_id: 's-1',
    run_id: 'r-1',
    tool_call_id: 't-1',
    topic: '项目技术方案',
    stage: 'planning',
    source: 'model',
    questions: [
      {
        id: 'stack',
        prompt: '用什么技术栈?',
        required: true,
        selection_mode: 'single',
        allow_custom: true,
        options: [
          { id: 'rust', title: 'Rust' },
          { id: 'ts', title: 'TypeScript' },
        ],
        recommended: ['rust'],
      },
      {
        id: 'scope',
        prompt: '先做哪部分?',
        required: false,
        selection_mode: 'open',
        allow_custom: true,
        options: [],
        recommended: [],
      },
    ],
    created: '2026-01-01T00:00:00+08:00',
    ...over,
  };
}

const flush = () =>
  Promise.resolve()
    .then(() => Promise.resolve())
    .then(() => Promise.resolve());

async function mount(pending: DecisionRequest[], recent: DecisionRecord[] = []) {
  state = {
    pending,
    recent,
    loading: false,
    error: null,
    sessionAuto: false,
    submit: vi.fn().mockResolvedValue({ live: true, status: 'resolved', summary: 'ok', resume_text: null }),
    auto: vi.fn().mockResolvedValue({ live: true, status: 'resolved', summary: 'auto', resume_text: null }),
    cancel: vi.fn().mockResolvedValue(undefined),
    restoreAsk: vi.fn().mockResolvedValue(undefined),
    refresh: vi.fn().mockResolvedValue(undefined),
  };
  act(() => {
    root.render(<DecisionPrompt state={state} onResume={vi.fn()} />);
  });
  await act(flush);
}

function button(text: string): HTMLButtonElement {
  const all = Array.from(container.querySelectorAll('button'));
  const hit = all.find((b) => b.textContent?.replace(/\s/g, '') === text.replace(/\s/g, ''));
  if (!hit) throw new Error(`找不到按钮:${text}`);
  return hit;
}

beforeEach(() => {
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
  container.innerHTML = '';
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

describe('DecisionPrompt', () => {
  it('renders grouped questions without preselecting recommended options', async () => {
    await mount([req()]);
    expect(container.querySelectorAll('.dec-q')).toHaveLength(2);
    expect(container.textContent).toContain('项目技术方案');
    const radios = container.querySelectorAll<HTMLInputElement>('input[type="radio"]');
    // 两个候选 + 「其他方案」伪选项
    expect(radios).toHaveLength(3);
    expect(Array.from(radios).some((r) => r.checked)).toBe(false);
    expect(container.textContent).toContain('推荐');
    expect(container.textContent).toContain('其他方案');
    // 未选中「其他方案」时不渲染输入框
    expect(container.querySelector('.dec-option-custom-input')).toBeNull();
  });

  it('reveals the custom input only after the pseudo option is selected', async () => {
    await mount([req()]);
    const radios = container.querySelectorAll<HTMLInputElement>('input[type="radio"]');
    act(() => {
      radios[2].click();
    });
    await act(flush);
    expect(container.querySelector('.dec-option-custom-input')).not.toBeNull();
  });

  it('mirrors the todo bar: count, progress and collapsible head', async () => {
    await mount([req()]);
    const head = container.querySelector<HTMLButtonElement>('.dec-head')!;
    expect(head.getAttribute('aria-expanded')).toBe('true');
    expect(container.querySelector('.dec-count')!.textContent).toBe('0/2');
    expect(container.querySelector('.dec-progress i')!.getAttribute('style')).toContain('0%');
    // 选中一题后头部读数与进度条同步推进
    const radios = container.querySelectorAll<HTMLInputElement>('input[type="radio"]');
    act(() => {
      radios[1].click();
    });
    await act(flush);
    expect(container.querySelector('.dec-count')!.textContent).toBe('1/2');
    expect(container.querySelector('.dec-progress i')!.getAttribute('style')).toContain('50%');
    act(() => {
      head.click();
    });
    await act(flush);
    expect(head.getAttribute('aria-expanded')).toBe('false');
    expect(container.querySelector('.dec-body')).toBeNull();
  });

  it('blocks submit when a required question is unanswered and focuses it', async () => {
    await mount([req()]);
    act(() => {
      button('提交决策').click();
    });
    await act(flush);
    expect(state.submit).not.toHaveBeenCalled();
    expect(container.querySelector('[role="alert"]')?.textContent).toContain('请先回答');
    expect(document.activeElement?.tagName).toBe('INPUT');
  });

  it('submits the selected option without custom text', async () => {
    await mount([req()]);
    const radio = container.querySelectorAll<HTMLInputElement>('input[type="radio"]')[1];
    act(() => {
      radio.click();
    });
    act(() => {
      button('提交决策').click();
    });
    await act(flush);
    expect(state.submit).toHaveBeenCalledTimes(1);
    const [id, answers] = (state.submit as ReturnType<typeof vi.fn>).mock.calls[0];
    expect(id).toBe('d-1');
    expect(answers[0]).toEqual({ question_id: 'stack', selected: ['ts'], custom: '' });
    // 开放题可留空(非必答)
    expect(answers[1]).toEqual({ question_id: 'scope', selected: [], custom: '' });
  });

  it('submits custom text through the 其他方案 option', async () => {
    await mount([req()]);
    const radios = container.querySelectorAll<HTMLInputElement>('input[type="radio"]');
    act(() => {
      radios[2].click();
    });
    await act(flush);
    const custom = container.querySelector<HTMLTextAreaElement>('.dec-option-custom-input')!;
    const setter = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')!.set!;
    act(() => {
      setter.call(custom, '只做后端');
      custom.dispatchEvent(new Event('input', { bubbles: true }));
    });
    act(() => {
      button('提交决策').click();
    });
    await act(flush);
    const [, answers] = (state.submit as ReturnType<typeof vi.fn>).mock.calls[0];
    // 伪选项 id 不会提交给后端,只提交文字
    expect(answers[0]).toEqual({ question_id: 'stack', selected: [], custom: '只做后端' });
  });

  it('keeps selections when submit fails and shows the error', async () => {
    await mount([req()]);
    (state.submit as ReturnType<typeof vi.fn>).mockRejectedValueOnce(new Error('网络中断'));
    const radio = container.querySelectorAll<HTMLInputElement>('input[type="radio"]')[0];
    act(() => {
      radio.click();
    });
    act(() => {
      button('提交决策').click();
    });
    await act(flush);
    expect(container.querySelector('[role="alert"]')?.textContent).toContain('网络中断');
    const checked = container.querySelectorAll<HTMLInputElement>('input[type="radio"]');
    expect(Array.from(checked).some((r) => r.checked)).toBe(true);
  });

  it('hands this decision to the model in one click', async () => {
    await mount([req()]);
    act(() => {
      button('由模型决定').click();
    });
    await act(flush);
    expect(state.auto).toHaveBeenCalledTimes(1);
    expect(state.auto).toHaveBeenCalledWith('d-1', 'task');
  });

  it('only marks required questions when some are optional', async () => {
    await mount([req()]);
    expect(container.querySelectorAll('.dec-required')).toHaveLength(1);
    act(() => {
      root.render(
        <DecisionPrompt
          state={{ ...state, pending: [req({ questions: [req().questions[0]] })] }}
          onResume={vi.fn()}
        />,
      );
    });
    await act(flush);
    expect(container.querySelectorAll('.dec-required')).toHaveLength(0);
  });

  it('resumes the original run when the backend reports it was interrupted', async () => {
    const onResume = vi.fn();
    state.pending = [req()];
    act(() => {
      root.render(<DecisionPrompt state={state} onResume={onResume} />);
    });
    (state.submit as ReturnType<typeof vi.fn>).mockResolvedValueOnce({
      live: false,
      status: 'resolved',
      summary: '已选择 Rust',
      resume_text: '已选择 Rust\n请继续',
    });
    const radio = container.querySelectorAll<HTMLInputElement>('input[type="radio"]')[0];
    act(() => {
      radio.click();
    });
    act(() => {
      button('提交决策').click();
    });
    await act(flush);
    expect(onResume).toHaveBeenCalledWith('已选择 Rust\n请继续', 's-1');
  });

  it('shows queued requests count when more than one is pending', async () => {
    await mount([req(), req({ decision_id: 'd-2', topic: '文章风格' })]);
    expect(container.textContent).toContain('还有 1 个待决策请求');
  });
});
