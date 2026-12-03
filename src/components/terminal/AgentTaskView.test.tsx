// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { SessionTrace } from '../../lib/toolTrace';
import { AgentTaskView } from './AgentTaskView';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const traces: SessionTrace[] = [
  {
    messageId: 1,
    created: '',
    trace: {
      server: 'builtin', tool: 'shell_exec', ok: true, content: 'first output',
      args: 'pnpm test', elapsedMs: 10, taskId: null, logId: null,
    },
  },
  {
    messageId: 2,
    created: '',
    trace: {
      server: 'builtin', tool: 'test_run', ok: false, content: 'second output',
      args: 'cargo test', elapsedMs: 20, taskId: null, logId: null,
    },
  },
];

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

async function render() {
  await act(() => {
    root.render(<AgentTaskView traces={traces} />);
    return Promise.resolve();
  });
}

function toggles() {
  return Array.from(container.querySelectorAll<HTMLButtonElement>('.term-agent-head'));
}

describe('AgentTaskView 逐条折叠', () => {
  it('每条命令默认只显示摘要，不渲染输出', async () => {
    await render();
    expect(toggles()).toHaveLength(2);
    expect(toggles().every((button) => button.getAttribute('aria-expanded') === 'false')).toBe(true);
    expect(container.querySelectorAll('.term-agent-out')).toHaveLength(0);
    expect(container.textContent).toContain('pnpm test');
    expect(container.textContent).toContain('cargo test');
    expect(container.textContent).not.toContain('first output');
    expect(container.textContent).not.toContain('second output');
  });

  it('展开一条不影响其他命令，再次点击可收起', async () => {
    await render();
    const [first, second] = toggles();
    await act(() => {
      first.dispatchEvent(new MouseEvent('click', { bubbles: true }));
      return Promise.resolve();
    });
    expect(toggles()[0].getAttribute('aria-expanded')).toBe('true');
    expect(toggles()[1].getAttribute('aria-expanded')).toBe('false');
    expect(container.textContent).toContain('first output');
    expect(container.textContent).not.toContain('second output');
    expect(second.isConnected).toBe(true);

    await act(() => {
      toggles()[0].dispatchEvent(new MouseEvent('click', { bubbles: true }));
      return Promise.resolve();
    });
    expect(container.querySelectorAll('.term-agent-out')).toHaveLength(0);
  });
});
