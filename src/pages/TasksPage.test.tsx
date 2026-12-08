// @vitest-environment jsdom
//! 任务中心:按对话归集、状态筛选/搜索、阶段与状态写回、回到对话。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { BoardData, BoardTask } from '../lib/ipc';
import TasksPage from './TasksPage';

const taskBoardList = vi.hoisted(() => vi.fn());
const taskUpdate = vi.hoisted(() => vi.fn());

vi.mock('../lib/ipc', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../lib/ipc')>();
  return { ...actual, taskBoardList, taskUpdate };
});

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function task(over: Partial<BoardTask> & { id: string; session_id: string }): BoardTask {
  return {
    session_title: '会话',
    project_name: null,
    title: '任务',
    goal: '',
    status: 'pending',
    phase: '',
    priority: 'normal',
    blocked: null,
    deadline: null,
    updated: '2026-12-07 10:00:00',
    steps_total: 0,
    steps_done: 0,
    ...over,
  };
}

function board(tasks: BoardTask[], total = tasks.length): BoardData {
  return { tasks, total, pending_approvals: 2, pending_decisions: 1 };
}

const flush = () =>
  Promise.resolve()
    .then(() => Promise.resolve())
    .then(() => Promise.resolve());

let container: HTMLDivElement;
let root: Root;

async function render() {
  await act(async () => {
    root.render(
      <MemoryRouter initialEntries={['/tasks']}>
        <Routes>
          <Route path="/tasks" element={<TasksPage />} />
          <Route path="/chat/:id" element={<div data-testid="chat-page">会话页</div>} />
        </Routes>
      </MemoryRouter>,
    );
    await Promise.resolve();
  });
  await flush();
}

function groups(): HTMLElement[] {
  return [...container.querySelectorAll<HTMLElement>('.tc-group')];
}

function cards(): HTMLElement[] {
  return [...container.querySelectorAll<HTMLElement>('.tc-card')];
}

function tab(label: string): HTMLButtonElement {
  return [...container.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find((b) =>
    b.textContent?.startsWith(label),
  )!;
}

function setQuery(value: string) {
  const input = container.querySelector<HTMLInputElement>('.tc-search input')!;
  const setter = Object.getOwnPropertyDescriptor(
    window.HTMLInputElement.prototype,
    'value',
  )!.set!;
  act(() => {
    setter.call(input, value);
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });
}

beforeEach(() => {
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
  taskUpdate.mockReset().mockResolvedValue(undefined);
  taskBoardList.mockReset().mockResolvedValue(
    board([
      task({
        id: 't1',
        session_id: 's1',
        session_title: '会话一',
        project_name: 'os lab',
        title: '写实验报告',
        goal: '整理 xv6 fork 实验记录',
        status: 'running',
        phase: 'executing',
        priority: 'high',
        updated: '2026-12-07 11:00:00',
        steps_total: 4,
        steps_done: 2,
      }),
      task({
        id: 't2',
        session_id: 's1',
        session_title: '会话一',
        project_name: 'os lab',
        title: '整理数据',
        status: 'done',
        updated: '2026-12-07 09:00:00',
      }),
      task({
        id: 't3',
        session_id: 's2',
        session_title: '会话二',
        title: '等待审批的脚本',
        status: 'paused',
        blocked: 'approval',
        updated: '2026-12-07 10:30:00',
      }),
    ]),
  );
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

describe('任务中心', () => {
  it('标题与指标来自真实 board 数据', async () => {
    await render();
    expect(container.querySelector('h1')?.textContent).toBe('任务中心');
    const kpis = [...container.querySelectorAll('.tc-kpi')].map((n) => n.textContent ?? '');
    expect(kpis.some((t) => t.includes('待审批') && t.includes('2'))).toBe(true);
    expect(kpis.some((t) => t.includes('待决策') && t.includes('1'))).toBe(true);
    expect(taskBoardList).toHaveBeenCalled();
  });

  it('按对话归集:有阻塞的对话排前,同对话任务进同一组', async () => {
    await render();
    const gs = groups();
    expect(gs).toHaveLength(2);
    expect(gs[0].getAttribute('aria-label')).toBe('对话:会话二');
    expect(gs[0].textContent).toContain('等待审批的脚本');
    expect(gs[1].getAttribute('aria-label')).toBe('对话:会话一');
    expect(gs[1].querySelectorAll('.tc-card')).toHaveLength(2);
    expect(gs[1].textContent).toContain('os lab');
  });

  it('状态筛选与搜索都只保留匹配项,并给出空态', async () => {
    await render();
    act(() => tab('待处理').click());
    expect(groups()).toHaveLength(1);
    expect(container.textContent).toContain('等待审批的脚本');
    expect(container.textContent).not.toContain('写实验报告');

    act(() => tab('全部').click());
    setQuery('整理数据');
    expect(cards()).toHaveLength(1);
    expect(container.textContent).toContain('整理数据');

    setQuery('不存在的关键词');
    expect(cards()).toHaveLength(0);
    expect(container.textContent).toContain('没有符合当前筛选的任务');

    // 空态提供一键清除筛选,回到全量
    const reset = container.querySelector<HTMLButtonElement>('.tc-reset')!;
    act(() => reset.click());
    expect(cards()).toHaveLength(3);
    expect(container.querySelector<HTMLInputElement>('.tc-search input')!.value).toBe('');
  });

  it('阶段与状态操作写回后端并重新拉取', async () => {
    await render();
    const t1card = cards().find((c) => c.textContent?.includes('写实验报告'))!;
    const plan = t1card.querySelector<HTMLButtonElement>('button[title="规划阶段:只读,禁止写入与执行"]')!;
    await act(async () => {
      plan.click();
      await Promise.resolve();
    });
    await flush();
    expect(taskUpdate).toHaveBeenCalledWith('t1', { phase: 'planning' });
    expect(taskBoardList).toHaveBeenCalledTimes(2);

    const done = t1card.querySelector<HTMLButtonElement>('.tc-mini.ok')!;
    await act(async () => {
      done.click();
      await Promise.resolve();
    });
    await flush();
    expect(taskUpdate).toHaveBeenCalledWith('t1', { status: 'done', phase: '' });
  });

  it('任务数超过后端上限时显示截断提示', async () => {
    taskBoardList.mockResolvedValue(
      board(
        [
          task({
            id: 't1',
            session_id: 's1',
            session_title: '会话一',
            title: '可见任务',
            status: 'running',
          }),
        ],
        512,
      ),
    );
    await render();
    expect(container.querySelector('.tc-trunc')?.textContent).toContain('共 512 条');
  });

  it('脏数据兜底:空标题/空会话名可读,非法截止时间不留空标签', async () => {
    taskBoardList.mockResolvedValue(
      board([
        task({
          id: 't9',
          session_id: 's9',
          session_title: '',
          title: '   ',
          deadline: 'not-a-date',
          status: 'running',
          updated: '2026-12-07 12:00:00',
        }),
      ]),
    );
    await render();
    expect(groups()[0].getAttribute('aria-label')).toBe('对话:未命名对话');
    expect(cards()[0].querySelector('.tc-card-title')?.textContent).toBe('未命名任务');
    // deadline 无法解析:不渲染只剩时钟图标的空标签
    expect(cards()[0].querySelectorAll('.tc-tag')).toHaveLength(0);
  });

  it('点击对话标题或「打开对话」回到对应会话', async () => {
    await render();
    const open = [...container.querySelectorAll<HTMLButtonElement>('.tc-group-open')][1];
    await act(async () => {
      open.click();
      await Promise.resolve();
    });
    expect(container.querySelector('[data-testid="chat-page"]')).not.toBeNull();
  });
});
