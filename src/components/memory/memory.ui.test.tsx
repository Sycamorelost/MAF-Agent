import { describe, expect, it, vi } from 'vitest';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('../../lib/ipc', async () => {
  const actual = await vi.importActual<typeof import('../../lib/ipc')>('../../lib/ipc');
  return {
    ...actual,
    memoryEntryUpdate: vi.fn(),
    memoryEntryDelete: vi.fn(),
    memoryEntryVersions: vi.fn(),
    memoryCompose: vi.fn(),
    onMemoryEntriesChanged: vi.fn(() => Promise.resolve(() => {})),
  };
});

import { EntryList } from './EntryList';
import { EntryEditor } from './EntryEditor';
import { InjectPreview } from './InjectPreview';
import { VersionDiff } from './VersionDiff';
import type { MemoryEntry } from '../../lib/ipc';

const entry = (over: Partial<MemoryEntry> = {}): MemoryEntry => ({
  id: 1,
  scope: 'session',
  owner_id: 's1',
  kind: 'fact',
  title: '技术栈',
  content: '统一用 pnpm',
  source: 'manual',
  status: 'active',
  pinned: false,
  confidence: 1,
  dedupe_key: 'k',
  source_session: null,
  source_msg_id: null,
  created: '2026-12-01T10:00:00+08:00',
  updated: '2026-12-01T10:00:00+08:00',
  ...over,
});

const html = (el: Parameters<typeof renderToStaticMarkup>[0]) => renderToStaticMarkup(el);

describe('记忆中心 · 列表与编辑', () => {
  it('条目列表按类型分组并保留候选标记', () => {
    const out = html(createElement(EntryList, {
      entries: [
        entry(),
        entry({ id: 2, kind: 'preference', title: '偏好', status: 'candidate' }),
      ],
      selectedId: 1,
      onSelect: () => {},
      onTogglePin: () => {},
    }));
    expect(out).toContain('事实与结论');
    expect(out).toContain('偏好与约束');
    expect(out).toContain('候选');
    expect(out).toContain('技术栈');
  });

  it('空作用域显示提示文案', () => {
    const out = html(createElement(EntryList, {
      entries: [] as MemoryEntry[],
      selectedId: null,
      onSelect: () => {},
      onTogglePin: () => {},
      emptyText: '还没有记忆',
    }));
    expect(out).toContain('还没有记忆');
  });

  it('候选条目在编辑器里给出接受 / 拒绝操作', () => {
    const out = html(createElement(EntryEditor, {
      entry: entry({ status: 'candidate' }),
      onSaved: () => {},
      onDeleted: () => {},
    }));
    expect(out).toContain('接受');
    expect(out).toContain('拒绝');
    expect(out).toContain('历史版本');
  });

  it('外部编辑冲突时显示采用磁盘版本入口', () => {
    const out = html(createElement(EntryEditor, {
      entry: entry(),
      conflict: true,
      onReload: () => {},
      onSaved: () => {},
      onDeleted: () => {},
    }));
    expect(out).toContain('磁盘上的记忆已被外部修改');
    expect(out).toContain('采用磁盘版本');
  });

  it('版本对比按旧 / 新两栏输出差异', () => {
    const out = html(createElement(VersionDiff, {
      oldText: '第一行\n旧内容',
      newText: '第一行\n新内容',
      oldLabel: '版本 1',
      newLabel: '当前内容',
    }));
    expect(out).toContain('版本 1');
    expect(out).toContain('当前内容');
    expect(out).toContain('旧内容');
    expect(out).toContain('新内容');
    expect(out).toContain('mc-diff-cell del');
    expect(out).toContain('mc-diff-cell add');
  });
});

describe('记忆中心 · 注入预览', () => {
  it('首帧渲染标题与展开开关', () => {
    const out = html(createElement(InjectPreview, { sessionId: 's1' }));
    expect(out).toContain('注入预览');
    expect(out).toContain('mc-preview-toggle');
    expect(out).toContain('收起');
  });
});
