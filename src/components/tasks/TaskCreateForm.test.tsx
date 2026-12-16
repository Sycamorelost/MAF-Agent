// @vitest-environment jsdom
//! 新建任务表单:默认选中最近会话,空标题禁止提交,提交后回调刷新。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { SessionRow, Task } from '../../lib/ipc';
import { TaskCreateForm } from './TaskCreateForm';

const listSessions = vi.hoisted(() => vi.fn());
const taskCreate = vi.hoisted(() => vi.fn());

vi.mock('../../lib/ipc', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../lib/ipc')>();
  return { ...actual, listSessions, taskCreate };
});

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function sessionRow(over: Partial<SessionRow> & { id: string }): SessionRow {
  return {
    title: '',
    created: '2026-12-01 10:00:00',
    updated: '2026-12-01 10:00:00',
    model_id: null,
    memory_version: 0,
    system_prompt: null,
    max_context_messages: 0,
    web_search_enabled: false,
    memory_injection_strategy: 'full',
    ...over,
  } as SessionRow;
}

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
  listSessions.mockReset().mockResolvedValue([
    sessionRow({ id: 's1', title: '最近的对话' }),
    sessionRow({ id: 's2', title: '更早的对话' }),
  ]);
  taskCreate.mockReset().mockResolvedValue({ id: 't-new' } as Task);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

async function render(over: Partial<{ onCreated: () => void; onCancel: () => void }> = {}) {
  const onCreated = vi.fn(over.onCreated ?? (() => undefined));
  const onCancel = vi.fn(over.onCancel ?? (() => undefined));
  await act(async () => {
    root.render(<TaskCreateForm onCancel={onCancel} onCreated={onCreated} />);
    await Promise.resolve();
  });
  return { onCreated, onCancel };
}

function setInput(selector: string, value: string) {
  const el = container.querySelector<HTMLInputElement | HTMLTextAreaElement>(selector)!;
  const proto =
    el instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
  const setter = Object.getOwnPropertyDescriptor(proto, 'value')!.set!;
  act(() => {
    setter.call(el, value);
    el.dispatchEvent(new Event('input', { bubbles: true }));
  });
}

function submitBtn(): HTMLButtonElement {
  return [...container.querySelectorAll<HTMLButtonElement>('.tc-create-actions button')].find(
    (b) => b.textContent?.includes('创建'),
  )!;
}

describe('TaskCreateForm', () => {
  it('默认选中最近会话,渲染归属选择与标题输入', async () => {
    await render();
    expect(listSessions).toHaveBeenCalled();
    const select = container.querySelector<HTMLSelectElement>('.tc-create-field select');
    // 有两个 select(归属 / 优先级),第一个是归属
    const first = container.querySelectorAll<HTMLSelectElement>('.tc-create-field select')[0];
    expect(first.value).toBe('s1');
    expect(first.options.length).toBe(2);
    expect(select).not.toBeNull();
  });

  it('空标题时提交按钮禁用,不发起 task_create', async () => {
    await render();
    expect(submitBtn().disabled).toBe(true);
    act(() => submitBtn().click());
    expect(taskCreate).not.toHaveBeenCalled();
  });

  it('填标题后提交:选中会话 + 标题 + 优先级,成功后触发 onCreated', async () => {
    const { onCreated } = await render();
    setInput('.tc-create-field input[aria-label="任务标题"]', '整理实验报告');
    // 切到第二个会话
    const sessionSelect = container.querySelectorAll<HTMLSelectElement>('.tc-create-field select')[0];
    act(() => {
      sessionSelect.value = 's2';
      sessionSelect.dispatchEvent(new Event('change', { bubbles: true }));
    });
    expect(submitBtn().disabled).toBe(false);
    await act(async () => {
      submitBtn().click();
      await Promise.resolve();
    });
    expect(taskCreate).toHaveBeenCalledWith('s2', '整理实验报告', '', 'normal');
    expect(onCreated).toHaveBeenCalled();
  });

  it('没有会话时给出提示且提交按钮禁用', async () => {
    listSessions.mockResolvedValue([]);
    await render();
    expect(container.textContent).toContain('没有可归属的对话');
    expect(submitBtn().disabled).toBe(true);
  });
});
