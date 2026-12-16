// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { MemoryRouter } from 'react-router-dom';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { SessionRow } from '../lib/ipc';
import { useSessionsStore } from '../stores/sessions';
import ArchivePage from './ArchivePage';

const listArchivedProjects = vi.hoisted(() => vi.fn());
const listProjects = vi.hoisted(() => vi.fn());
const setProjectArchived = vi.hoisted(() => vi.fn());
const uiConfirm = vi.hoisted(() => vi.fn());
const unarchive = vi.hoisted(() => vi.fn());
const removeMany = vi.hoisted(() => vi.fn());
const refresh = vi.hoisted(() => vi.fn());

vi.mock('../lib/ipc', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../lib/ipc')>();
  return { ...actual, listArchivedProjects, listProjects, setProjectArchived };
});
vi.mock('../components/confirmService', () => ({ uiConfirm }));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function session(id: string, title: string, updated: string): SessionRow {
  return {
    id,
    title,
    created: updated,
    updated,
    model_id: null,
    memory_version: 1,
    system_prompt: null,
    max_context_messages: 0,
    web_search_enabled: false,
    memory_injection_strategy: 'full',
    agent_id: null,
    active_branch: 'main',
    workbench_mode: 'chat',
    permission_mode: 'ask',
    project_id: null,
    archived: true,
    mode: '',
    plan_mode: false,
    pinned: false,
    tags: '',
  };
}

const flush = () =>
  Promise.resolve()
    .then(() => Promise.resolve())
    .then(() => Promise.resolve());

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
  listArchivedProjects.mockReset().mockResolvedValue([]);
  listProjects.mockReset().mockResolvedValue([]);
  setProjectArchived.mockReset().mockResolvedValue(undefined);
  uiConfirm.mockReset().mockResolvedValue(false);
  unarchive.mockReset().mockResolvedValue(undefined);
  removeMany.mockReset().mockResolvedValue(undefined);
  refresh.mockReset().mockResolvedValue(undefined);
  useSessionsStore.setState({
    archived: [],
    loaded: true,
    loading: false,
    unarchive,
    removeMany,
    refresh,
  });
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

async function render(archived: SessionRow[]) {
  useSessionsStore.setState({ archived });
  await act(async () => {
    root.render(
      <MemoryRouter>
        <ArchivePage />
      </MemoryRouter>,
    );
    await flush();
  });
}

function buttonByText(text: string): HTMLButtonElement | undefined {
  return [...container.querySelectorAll<HTMLButtonElement>('button')].find((b) =>
    (b.textContent ?? '').trim().startsWith(text),
  );
}

async function click(target: Element | undefined) {
  expect(target).toBeDefined();
  await act(async () => {
    target!.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    await flush();
  });
}

async function type(value: string) {
  const input = container.querySelector<HTMLInputElement>('input[type="search"]')!;
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
  await act(async () => {
    setter.call(input, value);
    input.dispatchEvent(new Event('input', { bubbles: true }));
    await flush();
  });
}

describe('归档中心搜索与状态', () => {
  it('中文标题搜索即时过滤，清空后恢复全部', async () => {
    await render([
      session('a', '周报草稿', '2026-03-01T00:00:00Z'),
      session('b', '会议纪要', '2026-02-01T00:00:00Z'),
    ]);
    expect(container.querySelectorAll('.arc-row')).toHaveLength(2);
    await type('周报');
    expect(container.querySelectorAll('.arc-row')).toHaveLength(1);
    expect(container.textContent).toContain('周报草稿');
    await type('不存在');
    expect(container.querySelectorAll('.arc-row')).toHaveLength(0);
    expect(container.textContent).toContain('没有匹配');
    await click(buttonByText('清除搜索'));
    expect(container.querySelectorAll('.arc-row')).toHaveLength(2);
  });

  it('空归档显示说明，不渲染空列表', async () => {
    await render([]);
    expect(container.textContent).toContain('还没有归档的会话');
    expect(container.querySelectorAll('.arc-row')).toHaveLength(0);
  });

  it('项目读取失败显示重试，会话归档仍可用（部分失败不清空）', async () => {
    listArchivedProjects.mockRejectedValue(new Error('offline'));
    listProjects.mockRejectedValue(new Error('offline'));
    await render([session('a', '周报草稿', '2026-03-01T00:00:00Z')]);
    await click(buttonByText('项目'));
    expect(container.textContent).toContain('归档项目暂时读取失败');
    expect(buttonByText('重试')).toBeDefined();
    await click(buttonByText('会话'));
    expect(container.textContent).toContain('周报草稿');
  });
});

describe('归档中心批量与删除', () => {
  it('批量恢复只提交被选中的会话', async () => {
    await render([
      session('a', '周报草稿', '2026-03-01T00:00:00Z'),
      session('b', '会议纪要', '2026-02-01T00:00:00Z'),
    ]);
    await click(buttonByText('批量管理'));
    const boxes = container.querySelectorAll<HTMLInputElement>('input.arc-check');
    expect(boxes).toHaveLength(2);
    await act(async () => {
      boxes[0].dispatchEvent(new MouseEvent('click', { bubbles: true }));
      await flush();
    });
    await click(buttonByText('恢复所选'));
    expect(unarchive).toHaveBeenCalledTimes(1);
    expect(unarchive).toHaveBeenCalledWith(['a']);
  });

  it('全选当前结果只覆盖筛选后的记录', async () => {
    await render([
      session('a', '周报草稿', '2026-03-01T00:00:00Z'),
      session('b', '会议纪要', '2026-02-01T00:00:00Z'),
    ]);
    await click(buttonByText('批量管理'));
    await type('周报');
    await click(buttonByText('全选当前结果'));
    expect(container.querySelector('.arc-batch-count')?.textContent).toContain('已选 1 项');
    await click(buttonByText('恢复所选'));
    expect(unarchive).toHaveBeenCalledWith(['a']);
  });

  it('删除需二次确认，取消后不调用删除', async () => {
    uiConfirm.mockResolvedValue(false);
    await render([session('a', '周报草稿', '2026-03-01T00:00:00Z')]);
    await click(buttonByText('删除'));
    expect(uiConfirm).toHaveBeenCalledTimes(1);
    expect(removeMany).not.toHaveBeenCalled();
  });

  it('恢复失败给出下一步指引，而不是静默失败', async () => {
    unarchive.mockRejectedValue(new Error('offline'));
    await render([session('a', '周报草稿', '2026-03-01T00:00:00Z')]);
    await click(buttonByText('恢复'));
    expect(container.textContent).toContain('恢复会话失败');
    expect(container.textContent).toContain('重试');
  });
});
