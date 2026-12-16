// @vitest-environment jsdom
//! W6 D-01 版本面板交互:列表、diff、手动快照、两步恢复。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { VersionDiff, VersionMeta } from '../../lib/ipc/docVersions';

const mocks = vi.hoisted(() => ({
  list: vi.fn(),
  snapshot: vi.fn(),
  diff: vi.fn(),
  restore: vi.fn(),
  remove: vi.fn(),
  read: vi.fn(),
  settingsGet: vi.fn(),
  settingsSave: vi.fn(),
}));

vi.mock('../../lib/ipc', () => ({
  docVersionList: mocks.list,
  docVersionSnapshot: mocks.snapshot,
  docVersionDiff: mocks.diff,
  docVersionRestore: mocks.restore,
  docVersionDelete: mocks.remove,
  docVersionRead: mocks.read,
  docVersionSettingsGet: mocks.settingsGet,
  docVersionSettingsSave: mocks.settingsSave,
}));

import { VersionPanel } from './VersionPanel';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function version(id: number, created: string, note = '手动快照'): VersionMeta {
  return {
    id,
    kind: 'note',
    doc_id: 'abcd1234',
    label: '测试笔记',
    source_path: 'D:/data/notes/abcd1234.md',
    file: `v${id}.snapshot`,
    size: 128,
    checksum: 'a'.repeat(64),
    note,
    created,
  };
}

function diffOf(v: VersionMeta, base: VersionMeta | null): VersionDiff {
  return {
    version: v,
    base,
    additions: 1,
    deletions: 1,
    truncated: false,
    note: null,
    hunks: [
      {
        id: 'h0',
        old_start: 1,
        old_lines: 2,
        new_start: 1,
        new_lines: 2,
        block_ids: ['c0'],
        lines: [
          { kind: ' ', old_no: 1, new_no: 1, text: 'same' },
          { kind: '-', old_no: 2, new_no: null, text: 'old line' },
          { kind: '+', old_no: null, new_no: 2, text: 'new line' },
        ],
      },
    ],
  };
}

let container: HTMLDivElement;
let root: Root;

const v3 = version(3, '2026-12-09T10:02:00+08:00', '自动快照');
const v2 = version(2, '2026-12-09T10:01:00+08:00');
const v1 = version(1, '2026-12-09T10:00:00+08:00');

beforeEach(() => {
  mocks.list.mockReset().mockResolvedValue([v3, v2, v1]);
  mocks.snapshot.mockReset().mockResolvedValue(version(4, '2026-12-09T10:03:00+08:00'));
  mocks.diff.mockReset().mockImplementation((id: number, baseId: number | null) => {
    const v = [v3, v2, v1].find((x) => x.id === id) ?? v3;
    const base = baseId == null ? null : ([v3, v2, v1].find((x) => x.id === baseId) ?? null);
    return Promise.resolve(diffOf(v, base));
  });
  mocks.restore.mockReset().mockResolvedValue({
    path: 'D:/data/notes/abcd1234.md',
    restored: true,
    snapshot_id: 9,
    note: null,
  });
  mocks.remove.mockReset().mockResolvedValue(undefined);

  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

async function mount(onRestored = vi.fn()) {
  await act(async () => {
    root.render(
      <VersionPanel
        kind="note"
        docId="abcd1234"
        path="D:/data/notes/abcd1234.md"
        label="测试笔记"
        sessionId="sess-1"
        onClose={() => {}}
        onRestored={onRestored}
      />,
    );
    await Promise.resolve();
    await Promise.resolve();
  });
  return onRestored;
}

async function flush() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
  });
}

function click(el: Element | null) {
  if (!el) throw new Error('元素不存在');
  act(() => (el as HTMLElement).click());
}

function clickByText(text: string) {
  const btn = Array.from(container.querySelectorAll('button')).find((b) =>
    (b.textContent ?? '').includes(text),
  );
  if (!btn) throw new Error(`未找到按钮: ${text}`);
  click(btn);
}

describe('VersionPanel', () => {
  it('加载版本列表,选择版本时按「上一版」计算行级 diff', async () => {
    await mount();
    expect(mocks.list).toHaveBeenCalledWith('note', 'abcd1234');
    expect(container.textContent).toContain('自动快照');
    expect(container.textContent).toContain('D:/data');

    const items = container.querySelectorAll<HTMLButtonElement>('.docver-item');
    expect(items.length).toBe(3);
    click(items[0]);
    await flush();

    expect(mocks.diff).toHaveBeenCalledWith(3, 2);
    expect(container.textContent).toContain('+1');
    expect(container.textContent).toContain('-1');
    expect(container.textContent).toContain('new line');
    expect(container.textContent).toContain('old line');
  });

  it('手动保存当前版本后刷新列表', async () => {
    await mount();
    clickByText('保存当前版本');
    await flush();
    expect(mocks.snapshot).toHaveBeenCalledWith({
      kind: 'note',
      docId: 'abcd1234',
      path: 'D:/data/notes/abcd1234.md',
      label: '测试笔记',
      sessionId: 'sess-1',
    });
    expect(mocks.list).toHaveBeenCalledTimes(2);
    expect(container.textContent).toContain('已保存当前文件版本');
  });

  it('恢复需二次确认,成功后回调并提示已自动保存', async () => {
    const onRestored = await mount();
    click(container.querySelectorAll<HTMLButtonElement>('.docver-item')[0]);
    await flush();
    clickByText('恢复到此版本');
    expect(container.textContent).toContain('恢复会覆盖当前文件');

    clickByText('确认恢复');
    await flush();
    expect(mocks.restore).toHaveBeenCalledWith(3, 'sess-1');
    expect(onRestored).toHaveBeenCalledTimes(1);
    expect(container.textContent).toContain('恢复前的当前内容已自动保存为最新版本');
  });

  it('列表读取失败展示可读错误', async () => {
    mocks.list.mockRejectedValueOnce(new Error('db down'));
    await mount();
    expect(container.textContent).toContain('db down');
  });

  it('删除版本需确认后调用后端', async () => {
    await mount();
    click(container.querySelector<HTMLButtonElement>('.docver-list li .icon-btn'));
    expect(container.textContent).toContain('删除该版本');
    clickByText('确认删除');
    await flush();
    expect(mocks.remove).toHaveBeenCalledWith(3);
  });

  it('空列表给出首份快照提示', async () => {
    mocks.list.mockResolvedValueOnce([]);
    await mount();
    expect(container.textContent).toContain('还没有版本');
  });

  it('大文件差异降级为提示但保留恢复入口', async () => {
    mocks.diff.mockResolvedValueOnce({
      ...diffOf(v3, null),
      additions: 0,
      deletions: 0,
      truncated: true,
      note: '文件超过 2000 行,请使用整文件恢复',
      hunks: [],
    });
    await mount();
    click(container.querySelectorAll<HTMLButtonElement>('.docver-item')[0]);
    await flush();
    expect(container.textContent).toContain('对比当前文件');
    expect(container.textContent).toContain('文件超过 2000 行');
    expect(container.textContent).toContain('恢复到此版本');
  });

  it('计算差异失败展示错误并清空详情', async () => {
    mocks.diff.mockRejectedValueOnce(new Error('diff failed'));
    await mount();
    click(container.querySelectorAll<HTMLButtonElement>('.docver-item')[0]);
    await flush();
    expect(container.textContent).toContain('diff failed');
    expect(container.textContent).toContain('选择左侧版本查看行级差异');
  });

  it('手动快照失败展示错误', async () => {
    mocks.snapshot.mockRejectedValueOnce(new Error('文件不存在'));
    await mount();
    clickByText('保存当前版本');
    await flush();
    expect(container.textContent).toContain('文件不存在');
  });

  it('恢复失败保留原状态且不触发回调', async () => {
    const onRestored = await mount();
    mocks.restore.mockRejectedValueOnce(new Error('校验失败,已中止'));
    click(container.querySelectorAll<HTMLButtonElement>('.docver-item')[0]);
    await flush();
    clickByText('恢复到此版本');
    clickByText('确认恢复');
    await flush();
    expect(container.textContent).toContain('校验失败,已中止');
    expect(onRestored).not.toHaveBeenCalled();
  });

  it('取消删除不调用后端', async () => {
    await mount();
    click(container.querySelector<HTMLButtonElement>('.docver-list li .icon-btn'));
    clickByText('取消');
    await flush();
    expect(mocks.remove).not.toHaveBeenCalled();
    expect(container.textContent).not.toContain('删除该版本');
  });
});
