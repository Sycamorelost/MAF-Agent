// @vitest-environment jsdom
//! D-04 逐 hunk 审阅:拒绝块回传、写回提示、撤销幂等入口。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../../lib/ipc/hunks', () => ({
  hunkReview: vi.fn(),
  hunkApply: vi.fn(),
  hunkUndo: vi.fn(),
}));

import { hunkApply, hunkReview, hunkUndo, type HunkDiff } from '../../lib/ipc/hunks';
import { HunkReview } from './HunkReview';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const diff: HunkDiff = {
  path: 'a.ts',
  truncated: false,
  additions: 1,
  deletions: 1,
  note: null,
  hunks: [
    {
      id: 'h0',
      old_start: 1,
      old_lines: 1,
      new_start: 1,
      new_lines: 1,
      block_ids: ['c0'],
      lines: [
        { kind: '-', old_no: 1, new_no: null, text: 'old' },
        { kind: '+', old_no: null, new_no: 1, text: 'new' },
      ],
    },
  ],
};

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  vi.mocked(hunkReview).mockResolvedValue(diff);
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.clearAllMocks();
});

function button(text: string): HTMLButtonElement {
  const found = [...container.querySelectorAll('button')].find((b) => (b.textContent ?? '').includes(text));
  if (!found) throw new Error(`找不到按钮:${text}`);
  return found;
}

async function flush() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

async function mount() {
  await act(async () => {
    root.render(<HunkReview checkpointId="cp1" path="a.ts" />);
    await Promise.resolve();
  });
  await flush();
}

describe('HunkReview', () => {
  it('默认全部接受,展示 hunk 行', async () => {
    await mount();

    expect(hunkReview).toHaveBeenCalledWith('cp1', 'a.ts');
    expect(container.textContent).toContain('old');
    expect(container.textContent).toContain('new');
    expect(button('应用').textContent).toContain('拒绝 0');
  });

  it('拒绝 hunk 后应用并回传 block_ids,可撤销', async () => {
    vi.mocked(hunkApply).mockResolvedValue({
      path: 'a.ts',
      written: true,
      accepted: 0,
      rejected: 1,
      log_id: 'log1',
      note: null,
    });
    vi.mocked(hunkUndo).mockResolvedValue({
      path: 'a.ts',
      restored: true,
      already: false,
      note: null,
    });
    await mount();

    act(() => {
      const box = container.querySelector('input[aria-label="拒绝 h0"]') as HTMLInputElement;
      box.click();
    });
    expect(button('应用').textContent).toContain('拒绝 1');

    await act(async () => {
      button('应用').click();
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(hunkApply).toHaveBeenCalledWith('cp1', 'a.ts', ['c0']);
    expect(container.textContent).toContain('已写回');

    await act(async () => {
      button('撤销上次写回').click();
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(hunkUndo).toHaveBeenCalledWith('log1');
    expect(container.textContent).toContain('已撤销');
  });

  it('文件过大时只显示降级提示,不展示 hunk', async () => {
    vi.mocked(hunkReview).mockResolvedValue({
      ...diff,
      truncated: true,
      hunks: [],
      note: '文件超过 200KB,请使用整文件检查点恢复',
    });
    await mount();

    expect(container.textContent).toContain('请使用整文件检查点恢复');
    expect(container.textContent).not.toContain('应用');
  });
});
