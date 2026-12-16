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
  it('默认空会话渲染 Obsidian 风格中央 pill 队列', async () => {
    await render(null);
    // 标题 + 4 条示例 prompt
    expect(container.querySelector('.main-empty')).not.toBeNull();
    expect(container.querySelector('.main-empty-title')?.textContent).toContain('今天想做点什么');
    expect(container.querySelectorAll('.main-empty-sug').length).toBe(4);
  });

  it('智能体绑定分支不混入默认示例', async () => {
    await render({ opening_message: '我是本次任务的助手' } as AgentTemplate);
    expect(container.textContent).toBe('我是本次任务的助手');
    expect(container.textContent).not.toContain('开始你的第一段对话吧');
    expect(container.textContent).not.toContain('今天想做点什么');
  });
});
