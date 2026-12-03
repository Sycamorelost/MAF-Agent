// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from 'vitest';

import { makeSessionPane } from './panes';
import { presetTree } from './tree';
import {
  SESSION_LAYOUT_KEY,
  forgetSessionLayout,
  layoutForSession,
  rememberLayout,
} from './sessionMemory';

function newId() {
  let n = 0;
  return () => `p${++n}`;
}

describe('分屏状态记忆', () => {
  beforeEach(() => localStorage.clear());

  it('按会话保存双栏布局', () => {
    const tree = presetTree('split', [makeSessionPane('p1', 's1'), makeSessionPane('p2', 's2')], newId());
    rememberLayout({ tree, tabOrder: ['p1', 'p2'], activeId: 'p1' });
    expect(localStorage.getItem(SESSION_LAYOUT_KEY)).toBeTruthy();

    const forS1 = layoutForSession('s1');
    expect(forS1?.tree.type).toBe('split');
    const forS2 = layoutForSession('s2');
    expect(forS2?.tabOrder).toEqual(['p1', 'p2']);
  });

  it('单面板布局不恢复(与普通会话页等价)', () => {
    const tree = presetTree('single', [makeSessionPane('p1', 's1')], newId());
    rememberLayout({ tree, tabOrder: ['p1'], activeId: 'p1' });
    expect(layoutForSession('s1')).toBeNull();
  });

  it('收敛为单面板后清除该会话的旧分屏记忆', () => {
    const split = presetTree(
      'split',
      [makeSessionPane('p1', 's1'), makeSessionPane('p2', 's2')],
      newId(),
    );
    rememberLayout({ tree: split, tabOrder: ['p1', 'p2'], activeId: 'p1' });
    expect(layoutForSession('s1')).not.toBeNull();

    const single = presetTree('single', [makeSessionPane('p1', 's1')], newId());
    rememberLayout({ tree: single, tabOrder: ['p1'], activeId: 'p1' });
    expect(layoutForSession('s1')).toBeNull();
  });

  it('未保存过的会话返回 null,删除会话可清除记忆', () => {
    const tree = presetTree('split', [makeSessionPane('p1', 's1'), makeSessionPane('p2', 's2')], newId());
    rememberLayout({ tree, tabOrder: ['p1', 'p2'], activeId: 'p1' });
    expect(layoutForSession('other')).toBeNull();
    forgetSessionLayout('s1');
    expect(layoutForSession('s1')).toBeNull();
  });

  it('损坏的存储数据不会抛错', () => {
    localStorage.setItem(SESSION_LAYOUT_KEY, '{bad json');
    expect(layoutForSession('s1')).toBeNull();
  });
});
