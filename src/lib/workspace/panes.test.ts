import { describe, expect, it } from 'vitest';

import {
  clearPane,
  makeSessionPane,
  parseWorkspace,
  planOpenDoc,
  resizePanes,
  serializeWorkspace,
  type DocRef,
  type WorkspaceSnapshot,
} from './panes';

let seq = 0;
const newId = () => `id-${(seq += 1)}`;

const doc = (path: string): DocRef => ({ path, name: path.split('/').pop() ?? path, sessionId: 's1' });

function snap(over: Partial<WorkspaceSnapshot> = {}): WorkspaceSnapshot {
  return {
    layout: 'split',
    panes: [makeSessionPane('a', 's1'), makeSessionPane('b', null)],
    active: 0,
    ...over,
  };
}

describe('工作区面板模型', () => {
  it('面板数量跟随布局增删,已有绑定保留', () => {
    const panes = resizePanes('six', [makeSessionPane('a', 's1')], newId);
    expect(panes).toHaveLength(6);
    expect(panes[0].sessionId).toBe('s1');
    expect(panes[5].kind).toBe('session');
    expect(resizePanes('single', panes, newId)).toHaveLength(1);
  });

  it('打开文件优先填空会话格', () => {
    const next = planOpenDoc(snap(), doc('/d/a.md'), newId);
    expect(next.layout).toBe('split');
    expect(next.active).toBe(1);
    expect(next.panes[1].kind).toBe('doc');
    expect(next.panes[1].doc?.path).toBe('/d/a.md');
  });

  it('没有空槽时自动升一档布局再打开', () => {
    const full: WorkspaceSnapshot = {
      layout: 'split',
      panes: [makeSessionPane('a', 's1'), makeSessionPane('b', 's2')],
      active: 0,
    };
    const next = planOpenDoc(full, doc('/d/b.md'), newId);
    expect(next.layout).toBe('triple');
    expect(next.panes).toHaveLength(3);
    expect(next.panes[2].kind).toBe('doc');
    expect(next.active).toBe(2);
  });

  it('六格已满时替换当前激活格', () => {
    const panes = resizePanes('six', [], newId).map((p, i) => ({ ...p, sessionId: `s${i}` }));
    const next = planOpenDoc({ layout: 'six', panes, active: 3 }, doc('/d/c.md'), newId);
    expect(next.layout).toBe('six');
    expect(next.active).toBe(3);
    expect(next.panes[3].kind).toBe('doc');
  });

  it('同一文件重复打开只激活,不新开格', () => {
    const opened = planOpenDoc(snap(), doc('/d/a.md'), newId);
    const again = planOpenDoc(opened, doc('/d/a.md'), newId);
    expect(again.panes.filter((p) => p.kind === 'doc')).toHaveLength(1);
    expect(again.active).toBe(1);
  });

  it('关闭面板退回未绑定会话格', () => {
    const panes = [makeSessionPane('a', 's1'), { ...makeSessionPane('b'), kind: 'doc' as const, doc: doc('/d/a.md') }];
    const next = clearPane(panes, 1);
    expect(next[1].kind).toBe('session');
    expect(next[1].doc).toBeNull();
  });

  it('持久化对非法输入安全回落,且序列化可还原', () => {
    expect(parseWorkspace(null, newId).layout).toBe('single');
    expect(parseWorkspace('not-json', newId).panes).toHaveLength(1);
    const state: WorkspaceSnapshot = {
      layout: 'grid4',
      panes: [
        makeSessionPane('a', 's1'),
        { id: 'b', kind: 'doc', sessionId: null, doc: doc('/d/a.md') },
      ],
      active: 1,
    };
    const back = parseWorkspace(serializeWorkspace(state), newId);
    expect(back.layout).toBe('grid4');
    expect(back.panes).toHaveLength(4);
    expect(back.panes[1].doc?.path).toBe('/d/a.md');
    expect(back.active).toBe(1);
  });
});
