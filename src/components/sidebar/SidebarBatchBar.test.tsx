// @vitest-environment jsdom
import { act, type ComponentProps } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ProjectRow } from '../../lib/ipc';
import { SidebarBatchBar } from './SidebarBatchBar';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

type Props = ComponentProps<typeof SidebarBatchBar>;

const projects = [
  { id: 'p1', name: '项目 Alpha' },
  { id: 'p2', name: '' },
] as ProjectRow[];

function makeProps(overrides: Partial<Props> = {}): Props {
  return {
    sel: {
      mode: true,
      selected: new Set(['s1']),
      begin: vi.fn(),
      end: vi.fn(),
      toggle: vi.fn(),
      toggleAll: vi.fn(),
    },
    count: 1,
    activeCount: 1,
    archivedCount: 0,
    projects,
    allIds: ['s1', 's2'],
    onArchive: vi.fn(),
    onRestore: vi.fn(),
    onMove: vi.fn(),
    onRemove: vi.fn(),
    ...overrides,
  };
}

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
  document.body.innerHTML = '';
});

async function renderBar(props: Props) {
  await act(async () => {
    root.render(<SidebarBatchBar {...props} />);
    await Promise.resolve();
  });
}

async function click(element: Element) {
  await act(async () => {
    (element as HTMLButtonElement).click();
    await Promise.resolve();
  });
}

function buttonByText(text: string, scope: ParentNode = container) {
  const button = [...scope.querySelectorAll('button')].find((item) => item.textContent?.includes(text));
  if (!button) throw new Error(`找不到按钮: ${text}`);
  return button;
}

describe('SidebarBatchBar', () => {
  it('展示选中摘要、可选范围,并保留全选与退出操作', async () => {
    const props = makeProps();
    await renderBar(props);

    expect(container.querySelector('.side-batch')?.getAttribute('aria-label')).toBe('批量操作');
    expect(container.querySelector('.side-batch-count')?.textContent).toBe('已选择 1 项');
    expect(container.querySelector('.side-batch-count')?.getAttribute('aria-live')).toBe('polite');
    expect(container.querySelector('.side-batch-total')?.textContent).toBe('共 2 个会话');

    const selectAll = buttonByText('全选');
    expect(selectAll.getAttribute('aria-pressed')).toBe('false');
    await click(selectAll);
    expect(props.sel.toggleAll).toHaveBeenCalledWith(['s1', 's2']);

    await click(container.querySelector('button[aria-label="退出多选"]')!);
    expect(props.sel.end).toHaveBeenCalledTimes(1);
  });

  it('全部选中时切换为取消全选并同步 pressed 状态', async () => {
    const props = makeProps({
      count: 2,
      activeCount: 2,
      sel: {
        ...makeProps().sel,
        selected: new Set(['s1', 's2']),
      },
    });
    await renderBar(props);

    const clearAll = buttonByText('取消全选');
    expect(clearAll.getAttribute('aria-pressed')).toBe('true');
    expect(clearAll.classList.contains('on')).toBe(true);
  });

  it('按选中项构成展示归档和恢复数量,并调用原操作', async () => {
    const props = makeProps({ count: 3, activeCount: 2, archivedCount: 1 });
    await renderBar(props);

    const archive = container.querySelector<HTMLButtonElement>('button[title="归档 2 个未归档会话"]')!;
    const restore = container.querySelector<HTMLButtonElement>('button[title="恢复 1 个已归档会话"]')!;
    expect(archive.textContent).toContain('2');
    expect(restore.textContent).toContain('1');

    await click(archive);
    await click(restore);
    await click(buttonByText('删除'));
    expect(props.onArchive).toHaveBeenCalledTimes(1);
    expect(props.onRestore).toHaveBeenCalledTimes(1);
    expect(props.onRemove).toHaveBeenCalledTimes(1);
  });

  it('空选择时隐藏归档恢复并禁用移动和删除', async () => {
    const props = makeProps({
      count: 0,
      activeCount: 0,
      archivedCount: 0,
      sel: { ...makeProps().sel, selected: new Set() },
    });
    await renderBar(props);

    expect(container.querySelector('button[title^="归档 "]')).toBeNull();
    expect(container.querySelector('button[title^="恢复 "]')).toBeNull();
    expect(buttonByText('移动到').disabled).toBe(true);
    expect(buttonByText('删除').disabled).toBe(true);
    expect(container.querySelectorAll('.side-batch-actions button')).toHaveLength(2);
  });

  it('没有可选会话时禁用全选', async () => {
    await renderBar(makeProps({ count: 0, activeCount: 0, allIds: [] }));
    expect(buttonByText('全选').disabled).toBe(true);
  });

  it('移动菜单支持项目与未分类,并同步展开状态', async () => {
    const props = makeProps();
    await renderBar(props);
    const move = buttonByText('移动到');
    expect(move.getAttribute('aria-haspopup')).toBe('menu');
    expect(move.getAttribute('aria-expanded')).toBe('false');

    await click(move);
    expect(move.getAttribute('aria-expanded')).toBe('true');
    await click(buttonByText('项目 Alpha', document.body));
    expect(props.onMove).toHaveBeenCalledWith('p1');
    expect(move.getAttribute('aria-expanded')).toBe('false');

    await click(move);
    await click(buttonByText('全部会话(未分类)', document.body));
    expect(props.onMove).toHaveBeenCalledWith(null);
    expect(move.getAttribute('aria-expanded')).toBe('false');
  });
});
