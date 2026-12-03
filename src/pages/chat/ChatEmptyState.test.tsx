// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { AgentTemplate } from '../../lib/ipc';
import { ChatEmptyState } from './ChatEmptyState';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

async function render(agent: AgentTemplate | null) {
  await act(() => {
    root.render(<ChatEmptyState agent={agent} onPickSuggestion={() => {}} />);
    return Promise.resolve();
  });
}

describe('ChatEmptyState', () => {
  it('普通空会话不渲染气泡图标与空容器', async () => {
    await render(null);
    expect(container.innerHTML).toBe('');
    expect(container.querySelector('svg')).toBeNull();
    expect(container.querySelector('.main-empty')).toBeNull();
  });

  it('保留智能体明确配置的开场白', async () => {
    await render({ opening_message: '我是本次任务的助手' } as AgentTemplate);
    expect(container.textContent).toBe('我是本次任务的助手');
    expect(container.textContent).not.toContain('开始你的第一段对话吧');
  });
});
