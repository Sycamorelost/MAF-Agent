import { describe, expect, it } from 'vitest';

import { makeInspectorPane, makeSessionPane, type WorkspacePane } from './panes';
import {
  findInspectorPane,
  leavesOf,
  makePaneNode,
  moveId,
  movePaneToEdge,
  paneIdsOf,
  parseWorkspaceV2,
  presetTree,
  removePaneNode,
  serializeWorkspaceV2,
  setSplitSizes,
  snapPaneToEdge,
  splitWithPane,
  type TreeNode,
} from './tree';

function ids() {
  let n = 0;
  return () => `p${++n}`;
}

function panes(count: number): WorkspacePane[] {
  return Array.from({ length: count }, (_, i) => makeSessionPane(`p${i + 1}`, `s${i + 1}`));
}

describe('分割树', () => {
  it('预设布局的叶子数量与顺序正确', () => {
    const newId = ids();
    expect(paneIdsOf(presetTree('single', panes(1), newId))).toEqual(['p1']);
    expect(paneIdsOf(presetTree('split', panes(2), newId))).toEqual(['p1', 'p2']);
    expect(paneIdsOf(presetTree('triple', panes(3), newId))).toEqual(['p1', 'p2', 'p3']);
    expect(paneIdsOf(presetTree('main-side', panes(3), newId))).toEqual(['p1', 'p2', 'p3']);
    // 2×2:左上、右上、左下、右下
    expect(paneIdsOf(presetTree('grid4', panes(4), newId))).toEqual(['p1', 'p2', 'p3', 'p4']);
    expect(paneIdsOf(presetTree('six', panes(6), newId))).toEqual(['p1', 'p2', 'p3', 'p4', 'p5', 'p6']);
  });

  it('格子不足时补空会话面板,多余面板被丢弃', () => {
    const newId = ids();
    const tree = presetTree('split', panes(3), newId);
    const leaves = leavesOf(tree);
    expect(leaves).toHaveLength(2);
    expect(leaves[1].pane.sessionId).toBe('s2');
    const single = presetTree('single', panes(3), ids());
    expect(paneIdsOf(single)).toEqual(['p1']);
  });

  it('splitWithPane 按方向决定新面板位置与分割轴', () => {
    const base = makePaneNode(makeSessionPane('a', 's1'));
    const left = splitWithPane(base, 'a', 'left', makeSessionPane('n', 's2'), ids());
    expect(left.type).toBe('split');
    if (left.type === 'split') {
      expect(left.direction).toBe('row');
      expect(paneIdsOf(left)).toEqual(['n', 'a']);
      expect(left.sizes).toEqual([0.5, 0.5]);
    }
    const bottom = splitWithPane(base, 'a', 'bottom', makeSessionPane('n', 's2'), ids());
    if (bottom.type === 'split') {
      expect(bottom.direction).toBe('column');
      expect(paneIdsOf(bottom)).toEqual(['a', 'n']);
    }
  });

  it('splitWithPane 支持自定义初始比例(检查器分屏用 3:1)', () => {
    const base = makePaneNode(makeSessionPane('a', 's1'));
    const tree = splitWithPane(
      base,
      'a',
      'right',
      makeInspectorPane('i', 's1'),
      ids(),
      [0.75, 0.25],
    );
    if (tree.type !== 'split') throw new Error('应为分割');
    expect(tree.sizes[0]).toBeCloseTo(0.75);
    expect(tree.sizes[1]).toBeCloseTo(0.25);
    expect(tree.children[1].type === 'pane' && tree.children[1].pane.kind).toBe('inspector');
  });

  it('findInspectorPane 按会话精确匹配', () => {
    const tree = splitWithPane(
      makePaneNode(makeSessionPane('a', 's1')),
      'a',
      'right',
      makeInspectorPane('i', 's1'),
      ids(),
    );
    expect(findInspectorPane(tree, 's1')?.id).toBe('i');
    expect(findInspectorPane(tree, 's2')).toBeNull();
  });

  it('snapPaneToEdge 让当前面板留在拖入侧,另一侧为空会话', () => {
    const base = makePaneNode(makeSessionPane('a', 's1'));
    const tree = snapPaneToEdge(base, 'a', 'left', ids());
    if (tree.type !== 'split') throw new Error('应为分割');
    expect(paneIdsOf(tree)).toEqual(['a', 'p1']);
    expect(leavesOf(tree)[1].pane.sessionId).toBeNull();
  });

  it('movePaneToEdge 把源面板搬到目标一侧并折叠原分割', () => {
    // a | (b / c) 三栏,把 a 移动到 c 的下方
    let tree: TreeNode = presetTree('main-side', panes(3), ids());
    tree = movePaneToEdge(tree, 'p1', 'p3', 'bottom', ids());
    expect(paneIdsOf(tree)).toEqual(['p2', 'p3', 'p1']);
    expect(leavesOf(tree).every((n) => n.pane.sessionId)).toBe(true);
  });

  it('removePaneNode 折叠只剩一个子节点的分割,删空返回 null', () => {
    const tree = presetTree('split', panes(2), ids());
    const one = removePaneNode(tree, 'p2');
    expect(one?.type).toBe('pane');
    const none = removePaneNode(makePaneNode(makeSessionPane('x')), 'x');
    expect(none).toBeNull();
  });

  it('setSplitSizes 归一化比例并保留结构', () => {
    const tree = presetTree('split', panes(2), ids());
    if (tree.type !== 'split') throw new Error('应为分割');
    const next = setSplitSizes(tree, tree.id, [3, 1]);
    if (next.type !== 'split') throw new Error('应为分割');
    expect(next.sizes[0]).toBeCloseTo(0.75);
    expect(next.sizes[1]).toBeCloseTo(0.25);
    expect(paneIdsOf(next)).toEqual(['p1', 'p2']);
  });
});

describe('持久化与迁移', () => {
  it('v2 往返保持不变', () => {
    const snap = { tree: presetTree('split', panes(2), ids()), tabOrder: ['p1', 'p2'], activeId: 'p2' };
    const parsed = parseWorkspaceV2(serializeWorkspaceV2(snap), ids());
    expect(paneIdsOf(parsed.tree)).toEqual(['p1', 'p2']);
    expect(parsed.tabOrder).toEqual(['p1', 'p2']);
    expect(parsed.activeId).toBe('p2');
  });

  it('v1(6 宫格 + panes)自动迁移成树', () => {
    const raw = JSON.stringify({
      layout: 'grid4',
      panes: panes(4).map((p) => ({ id: p.id, kind: 'session', sessionId: p.sessionId, doc: null })),
      active: 2,
    });
    const parsed = parseWorkspaceV2(raw, ids());
    expect(paneIdsOf(parsed.tree)).toEqual(['p1', 'p2', 'p3', 'p4']);
    expect(parsed.activeId).toBe('p3');
  });

  it('非法输入/损坏 JSON 回落单栏空会话', () => {
    const bad = parseWorkspaceV2('{oops', ids());
    expect(leavesOf(bad.tree)).toHaveLength(1);
    expect(bad.activeId).toBe(bad.tabOrder[0]);
    const empty = parseWorkspaceV2(null, ids());
    expect(leavesOf(empty.tree)[0].pane.sessionId).toBeNull();
  });

  it('检查器面板往返保留 kind 与绑定会话', () => {
    const tree = splitWithPane(
      makePaneNode(makeSessionPane('p1', 's1')),
      'p1',
      'right',
      makeInspectorPane('i1', 's1'),
      ids(),
    );
    const snap = { tree, tabOrder: ['p1', 'i1'], activeId: 'p1' };
    const parsed = parseWorkspaceV2(serializeWorkspaceV2(snap), ids());
    const panes = leavesOf(parsed.tree).map((n) => n.pane);
    expect(panes.map((p) => p.kind)).toEqual(['session', 'inspector']);
    expect(panes[1].sessionId).toBe('s1');
  });

  it('缺少会话的检查器节点回落为会话面板,不产生空壳', () => {
    const raw = JSON.stringify({
      v: 2,
      tree: {
        type: 'pane',
        id: 'i1',
        pane: { id: 'i1', kind: 'inspector', sessionId: null, doc: null },
      },
      tabOrder: ['i1'],
      activeId: 'i1',
    });
    const parsed = parseWorkspaceV2(raw, ids());
    expect(leavesOf(parsed.tree)[0].pane.kind).toBe('session');
  });

  it('tabOrder 只保留存在的叶子并按树补齐', () => {
    const snap = { tree: presetTree('split', panes(2), ids()), tabOrder: ['p2', 'ghost'], activeId: 'ghost' };
    const parsed = parseWorkspaceV2(serializeWorkspaceV2(snap), ids());
    expect(parsed.tabOrder).toEqual(['p2', 'p1']);
    expect(parsed.activeId).toBe('p2');
  });
});

describe('标签排序', () => {
  it('moveId 把元素移动到目标位置', () => {
    expect(moveId(['a', 'b', 'c'], 'a', 'c')).toEqual(['b', 'c', 'a']);
    expect(moveId(['a', 'b', 'c'], 'c', 'a')).toEqual(['c', 'a', 'b']);
    expect(moveId(['a', 'b'], 'a', 'a')).toEqual(['a', 'b']);
    expect(moveId(['a', 'b'], 'x', 'a')).toEqual(['a', 'b']);
  });
});
