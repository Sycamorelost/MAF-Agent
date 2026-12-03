import { describe, expect, it } from 'vitest';

import type { AttachmentEntry, AttachmentMeta } from '../ipc';
import { filterEntries, scopeGroups, sessionOptions, sortEntries } from './filter';

function entry(over: Partial<AttachmentEntry> & { name?: string; kind?: AttachmentMeta['kind'] } = {}): AttachmentEntry {
  const { name, kind, ...rest } = over;
  return {
    asset_id: rest.asset_id ?? 'a1',
    reference_count: 1,
    references: [],
    available: true,
    message_id: 1,
    session_id: 's1',
    session_title: '会话一',
    branch_id: 'b1',
    created: '2026-12-01T10:00:00Z',
    parse_lang: null,
    chunk_target: null,
    chunk_overlap: null,
    doc_chars: null,
    page_count: null,
    section_count: null,
    parsed_at: null,
    retrieval_signal: null,
    meta: {
      name: name ?? 'a.pdf',
      path: '/p/a',
      kind: kind ?? 'pdf',
      size: 1024,
      extracted_text: null,
      doc_id: null,
      chunk_count: null,
      summary: null,
      extract_note: null,
      asset_id: 'a1',
      reference_id: 'r1',
    },
    ...rest,
  };
}

describe('附件中心筛选', () => {
  const list = [
    entry({ asset_id: 'a', name: '样例报告.pdf', kind: 'pdf' }),
    entry({ asset_id: 'b', name: '数据治理.docx', kind: 'docx', session_id: 's2', session_title: '会话二' }),
    entry({ asset_id: 'c', name: 'IMG_001.png', kind: 'image', session_id: 's2' }),
  ];

  it('按会话筛选', () => {
    expect(filterEntries(list, { sessionId: 's2' }).map((e) => e.asset_id)).toEqual(['b', 'c']);
  });

  it('按类型筛选', () => {
    expect(filterEntries(list, { kind: 'pdf' }).map((e) => e.asset_id)).toEqual(['a']);
  });

  it('会话 + 类型 + 关键字可组合', () => {
    expect(filterEntries(list, { sessionId: 's2', kind: 'image' }).map((e) => e.asset_id)).toEqual(['c']);
    expect(filterEntries(list, { q: '数据', sessionId: 's2' }).map((e) => e.asset_id)).toEqual(['b']);
    expect(filterEntries(list, { q: '不存在' })).toEqual([]);
  });

  it('空条件返回全部', () => {
    expect(filterEntries(list, {})).toHaveLength(3);
  });
});

describe('会话选项', () => {
  it('按最近文件时间倒序并统计数量', () => {
    const opts = sessionOptions([
      entry({ session_id: 'old', session_title: '旧会话', created: '2026-11-01T00:00:00Z' }),
      entry({ session_id: 'new', session_title: '新会话', created: '2026-12-02T00:00:00Z' }),
      entry({ session_id: 'new', session_title: '新会话', created: '2026-12-01T00:00:00Z' }),
    ]);
    expect(opts.map((o) => o.id)).toEqual(['new', 'old']);
    expect(opts[0].count).toBe(2);
  });

  it('不传 projectOf 时 projectId 为 null', () => {
    const opts = sessionOptions([entry({ session_id: 's1' })]);
    expect(opts[0].projectId).toBeNull();
  });

  it('传入 projectOf 时写入 projectId', () => {
    const opts = sessionOptions(
      [entry({ session_id: 's1' }), entry({ session_id: 's2' })],
      (id) => (id === 's1' ? 'p1' : null),
    );
    expect(opts.find((o) => o.id === 's1')?.projectId).toBe('p1');
    expect(opts.find((o) => o.id === 's2')?.projectId).toBeNull();
  });
});

describe('会话范围分组', () => {
  const opts = sessionOptions(
    [
      entry({ session_id: 'a1', session_title: 'A1', created: '2026-12-04T00:00:00Z' }),
      entry({ session_id: 'a1', session_title: 'A1', created: '2026-12-03T00:00:00Z' }),
      entry({ session_id: 'loose', session_title: '散会话', created: '2026-12-02T00:00:00Z' }),
      entry({ session_id: 'b1', session_title: 'B1', created: '2026-12-01T00:00:00Z' }),
    ],
    (id) => (id === 'a1' ? 'pa' : id === 'b1' ? 'pb' : null),
  );
  const projects = [
    { id: 'pb', name: '项目B' },
    { id: 'empty', name: '空项目' },
    { id: 'pa', name: '项目A' },
  ];

  it('按项目顺序分组,普通会话留在 loose', () => {
    const g = scopeGroups(opts, projects);
    expect(g.projectGroups.map((x) => x.id)).toEqual(['pb', 'pa']);
    expect(g.projectGroups.map((x) => x.name)).toEqual(['项目B', '项目A']);
    expect(g.projectGroups[1].items.map((o) => o.id)).toEqual(['a1']);
    expect(g.loose.map((o) => o.id)).toEqual(['loose']);
  });

  it('空项目不渲染,会话计数保留', () => {
    const g = scopeGroups(opts, projects);
    expect(g.projectGroups.some((x) => x.id === 'empty')).toBe(false);
    expect(g.projectGroups[1].items[0].count).toBe(2);
  });

  it('无文件的会话不出现;没有项目时全部归入 loose', () => {
    const g = scopeGroups(opts, []);
    expect(g.projectGroups).toEqual([]);
    expect(g.loose.map((o) => o.id)).toEqual(['a1', 'loose', 'b1']);
    expect(scopeGroups([], projects)).toEqual({ projectGroups: [], loose: [] });
  });
});

describe('排序', () => {
  const list = [
    entry({ asset_id: 'a', name: 'b.pdf', created: '2026-12-01T00:00:00Z' }),
    entry({ asset_id: 'b', name: 'a.pdf', created: '2026-12-02T00:00:00Z' }),
    entry({ asset_id: 'c', name: 'c.pdf', created: '2026-11-30T00:00:00Z' }),
  ];

  it('按名称/时间升降序', () => {
    expect(sortEntries(list, 'name', 'asc').map((e) => e.asset_id)).toEqual(['b', 'a', 'c']);
    expect(sortEntries(list, 'time', 'desc').map((e) => e.asset_id)).toEqual(['b', 'a', 'c']);
    expect(sortEntries(list, 'time', 'asc').map((e) => e.asset_id)).toEqual(['c', 'a', 'b']);
  });

  it('不修改原数组', () => {
    const ids = list.map((e) => e.asset_id);
    sortEntries(list, 'name', 'asc');
    expect(list.map((e) => e.asset_id)).toEqual(ids);
  });
});
