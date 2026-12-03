// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from 'vitest';

import { makeInspectorPane, makeSessionPane } from '../lib/workspace/panes';
import { leavesOf, makePaneNode, presetTree, splitWithPane } from '../lib/workspace/tree';
import { useWorkspaceStore } from './workspace';

function newId() {
  let n = 0;
  return () => `p${++n}`;
}

const reset = () => {
  const pane = makeSessionPane('reset', null);
  useWorkspaceStore
    .getState()
    .restore({ tree: { type: 'pane', id: pane.id, pane }, tabOrder: [pane.id], activeId: pane.id });
};

describe('工作区分屏记忆(store)', () => {
  beforeEach(() => {
    localStorage.clear();
    reset();
  });

  it('恢复会话时保持多面板布局,并激活该会话所在面板', () => {
    const tree = presetTree(
      'split',
      [makeSessionPane('p1', 's1'), makeSessionPane('p2', 's2')],
      newId(),
    );
    useWorkspaceStore.getState().restore({ tree, tabOrder: ['p1', 'p2'], activeId: 'p1' });

    expect(useWorkspaceStore.getState().restoreForSession('s2')).toBe(true);
    const s = useWorkspaceStore.getState();
    expect(s.activeId).toBe('p2');
    expect(leavesOf(s.tree).map((n) => n.pane.sessionId)).toEqual(['s1', 's2']);
  });

  it('单面板布局不恢复,交给普通会话页', () => {
    useWorkspaceStore.getState().bindSession(
      useWorkspaceStore.getState().tabOrder[0],
      'solo',
    );
    expect(useWorkspaceStore.getState().restoreForSession('solo')).toBe(false);
    expect(leavesOf(useWorkspaceStore.getState().tree)).toHaveLength(1);
  });

  it('未记忆过的会话返回 false', () => {
    expect(useWorkspaceStore.getState().restoreForSession('never')).toBe(false);
  });

  it('restoreForSession 激活会话面板而不是检查器面板', () => {
    const base = makePaneNode(makeSessionPane('p1', 's1'));
    const tree = splitWithPane(base, 'p1', 'right', makeInspectorPane('i1', 's1'), newId(), [
      0.75, 0.25,
    ]);
    useWorkspaceStore.getState().restore({ tree, tabOrder: ['p1', 'i1'], activeId: 'i1' });

    expect(useWorkspaceStore.getState().restoreForSession('s1')).toBe(true);
    expect(useWorkspaceStore.getState().activeId).toBe('p1');
  });
});

describe('检查器分屏(store)', () => {
  beforeEach(() => {
    localStorage.clear();
    reset();
  });

  it('在会话面板右侧创建检查器,并按 3:1 分屏', () => {
    const paneId = useWorkspaceStore.getState().tabOrder[0];
    useWorkspaceStore.getState().bindSession(paneId, 's1');
    const inspectorId = useWorkspaceStore.getState().openInspector(paneId);

    expect(inspectorId).toBeTruthy();
    const s = useWorkspaceStore.getState();
    const leaves = leavesOf(s.tree);
    expect(leaves.map((n) => n.pane.kind)).toEqual(['session', 'inspector']);
    expect(leaves[1].pane.sessionId).toBe('s1');
    expect(s.activeId).toBe(paneId);
    if (s.tree.type !== 'split') throw new Error('应为分割');
    expect(s.tree.direction).toBe('row');
    expect(s.tree.sizes[0]).toBeCloseTo(0.75);
  });

  it('同一会话重复打开只激活已有检查器,不重复分屏', () => {
    const paneId = useWorkspaceStore.getState().tabOrder[0];
    useWorkspaceStore.getState().bindSession(paneId, 's1');
    const first = useWorkspaceStore.getState().openInspector(paneId);
    const second = useWorkspaceStore.getState().openInspector(paneId);

    expect(second).toBe(first);
    expect(leavesOf(useWorkspaceStore.getState().tree)).toHaveLength(2);
  });

  it('toggleInspector 关闭已存在的检查器', () => {
    const paneId = useWorkspaceStore.getState().tabOrder[0];
    useWorkspaceStore.getState().bindSession(paneId, 's1');
    useWorkspaceStore.getState().openInspector(paneId);
    useWorkspaceStore.getState().toggleInspector(paneId);

    const leaves = leavesOf(useWorkspaceStore.getState().tree);
    expect(leaves).toHaveLength(1);
    expect(leaves[0].pane.kind).toBe('session');
  });

  it('单会话页进入时建立「会话 + 检查器」两栏', () => {
    expect(useWorkspaceStore.getState().openInspectorForSession('s9')).toBe(true);
    const s = useWorkspaceStore.getState();
    const leaves = leavesOf(s.tree);
    expect(leaves.map((n) => n.pane.kind)).toEqual(['session', 'inspector']);
    expect(leaves.every((n) => n.pane.sessionId === 's9')).toBe(true);
    expect(s.activeId).toBe(leaves[0].id);
  });

  it('bindInspectorSession 只允许检查器面板改绑', () => {
    const paneId = useWorkspaceStore.getState().tabOrder[0];
    useWorkspaceStore.getState().bindSession(paneId, 's1');
    const inspectorId = useWorkspaceStore.getState().openInspector(paneId)!;
    useWorkspaceStore.getState().bindInspectorSession(inspectorId, 's2');

    const inspector = leavesOf(useWorkspaceStore.getState().tree).find(
      (n) => n.id === inspectorId,
    );
    expect(inspector?.pane.sessionId).toBe('s2');
    // 非检查器面板调用应被忽略
    useWorkspaceStore.getState().bindInspectorSession(paneId, 's3');
    const chat = leavesOf(useWorkspaceStore.getState().tree).find((n) => n.id === paneId);
    expect(chat?.pane.sessionId).toBe('s1');
  });
});
