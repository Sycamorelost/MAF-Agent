import { describe, expect, it } from 'vitest';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { SearchResults } from '../../lib/ipc';
import SearchResultList, { buildSearchItems } from './SearchResultList';

const RES: SearchResults = {
  sessions: [{ id: 's1', title: '季度复盘', updated: '2026-11-01T10:00:00Z' }],
  messages: [
    {
      session_id: 's1',
      session_title: '季度复盘',
      message_id: 9,
      role: 'user',
      snippet: '关于营收的讨论',
      created: '2026-11-01T10:00:00Z',
      branch_id: 'main',
    },
  ],
  memory: [{ session_id: 's1', session_title: '季度复盘', snippet: '长期偏好:简洁输出' }],
  notes: [{ id: 'n1', title: '营收笔记', snippet: '营收拆解方法', updated: '2026-11-02T10:00:00Z' }],
  attachments: [
    {
      path: 'D:\\att\\a.pdf',
      name: 'report.pdf',
      kind: 'pdf',
      session_id: 's1',
      session_title: '季度复盘',
      message_id: 3,
      branch_id: 'main',
      snippet: '本季度营收同比增长',
    },
  ],
};

const render = (items: ReturnType<typeof buildSearchItems>, extra: Record<string, unknown> = {}) =>
  renderToStaticMarkup(
    createElement(SearchResultList, {
      items,
      activeIdx: 0,
      onActive: () => {},
      onPick: () => {},
      query: '营收',
      ...extra,
    }),
  );

describe('全局搜索多源结果', () => {
  it('按会话 / 消息 / 记忆 / 知识库 / 附件顺序拍平', () => {
    const items = buildSearchItems(RES);
    expect(items.map((i) => i.kind)).toEqual([
      'session',
      'message',
      'memory',
      'note',
      'attachment',
    ]);
  });

  it('附件条目带类型标签与来源会话', () => {
    const items = buildSearchItems(RES);
    const att = items.find((i) => i.kind === 'attachment');
    expect(att && 'meta' in att ? att.meta : '').toContain('PDF');
    expect(att && 'meta' in att ? att.meta : '').toContain('来源:季度复盘');
  });

  it('渲染分组标题与数量,顺序与条目一致', () => {
    const html = render(buildSearchItems(RES));
    const labels = ['会话', '消息', '记忆', '知识库', '附件'];
    const positions = labels.map((l) => html.indexOf(`${l}<span`));
    expect(positions.every((p) => p >= 0)).toBe(true);
    expect([...positions].sort((a, b) => a - b)).toEqual(positions);
    expect(html).toContain('本季度营收同比增长');
  });

  it('空结果给出无匹配提示', () => {
    const html = render([]);
    expect(html).toContain('没有匹配');
  });

  it('加载中与失败态优先展示', () => {
    expect(render([], { loading: true })).toContain('搜索中');
    expect(render([], { error: '网络异常' })).toContain('搜索失败');
  });
});

describe('全局搜索 · 工作台三路(P0-3)', () => {
  const RES_WB: SearchResults = {
    ...RES,
    tasks: [
      {
        id: 't-1',
        session_id: 's1',
        session_title: '季度复盘',
        title: '跑通营收拆解',
        snippet: '验证样本A收敛',
        status: 'running',
        updated: '2026-12-14T09:00:00+08:00',
      },
    ],
    decisions: [
      {
        decision_id: 'd-1',
        session_id: 's1',
        session_title: '季度复盘',
        topic: '是否引入新依赖',
        snippet: '先看体积影响',
        status: 'pending',
        created: '2026-12-14T09:00:00+08:00',
      },
    ],
    deliverables: [
      {
        id: 7,
        session_id: 's1',
        session_title: '季度复盘',
        message_id: 12,
        name: 'chart.png',
        path: 'out/chart.png',
        note: '主图',
        created: '2026-12-14T09:00:00',
      },
    ],
  };

  it('任务 / 决策 / 产物三路追加到末尾', () => {
    const items = buildSearchItems(RES_WB);
    const kinds = items.map((i) => i.kind);
    expect(kinds).toContain('task');
    expect(kinds).toContain('decision');
    expect(kinds).toContain('deliverable');
    // 顺序:在原有 5 类之后
    expect(kinds.indexOf('task')).toBeGreaterThan(kinds.indexOf('attachment'));
    expect(kinds.indexOf('decision')).toBeGreaterThan(kinds.indexOf('task'));
    expect(kinds.indexOf('deliverable')).toBeGreaterThan(kinds.indexOf('decision'));
  });

  it('任务条目携带 taskId 与状态元信息', () => {
    const items = buildSearchItems(RES_WB);
    const t = items.find((i) => i.kind === 'task') as Extract<(typeof items)[number], { kind: 'task' }>;
    expect(t.taskId).toBe('t-1');
    expect(t.meta).toContain('running');
    expect(t.meta).toContain('季度复盘');
  });

  it('决策条目携带 decisionId,产物条目携带 messageId', () => {
    const items = buildSearchItems(RES_WB);
    const d = items.find((i) => i.kind === 'decision') as Extract<(typeof items)[number], { kind: 'decision' }>;
    expect(d.decisionId).toBe('d-1');
    const v = items.find((i) => i.kind === 'deliverable') as Extract<(typeof items)[number], { kind: 'deliverable' }>;
    expect(v.deliverableId).toBe(7);
    expect(v.messageId).toBe(12);
  });
});
