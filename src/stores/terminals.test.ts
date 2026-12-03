import { beforeEach, describe, expect, it } from 'vitest';
import { useTerminalsStore, workspaceKey } from './terminals';

const K = 's:session-1';

describe('workspaceKey', () => {
  it('会话优先,其次 cwd,最后 default', () => {
    expect(workspaceKey('s1', 'D:/a')).toBe('s:s1');
    expect(workspaceKey(null, 'D:/a')).toBe('w:D:/a');
    expect(workspaceKey(undefined, undefined)).toBe('default');
  });
});

describe('terminals store', () => {
  beforeEach(() => {
    useTerminalsStore.setState({ byKey: {} });
  });

  it('addTab 自增编号并设为激活', () => {
    const s = useTerminalsStore.getState();
    s.addTab(K, 't1');
    s.addTab(K, 't2');
    const ws = useTerminalsStore.getState().byKey[K]!;
    expect(ws.tabs.map((t) => t.label)).toEqual(['终端 1', '终端 2']);
    expect(ws.activeId).toBe('t2');
    expect(ws.initialized).toBe(true);
  });

  it('adopt 不重复登记已存在的终端(避免切回项目时新建)', () => {
    useTerminalsStore.getState().addTab(K, 't1');
    useTerminalsStore.getState().adopt(K, [{ id: 't1', shell: 'powershell.exe', exit_code: null }]);
    const ws = useTerminalsStore.getState().byKey[K]!;
    expect(ws.tabs).toHaveLength(1);
    expect(ws.tabs[0].id).toBe('t1');
  });

  it('adopt 把后端仍存活但本地缺失的终端补进来', () => {
    useTerminalsStore.getState().addTab(K, 't1');
    useTerminalsStore.getState().adopt(K, [
      { id: 't1', shell: 'powershell.exe', exit_code: null },
      { id: 't9', shell: 'cmd.exe', exit_code: null },
    ]);
    const ws = useTerminalsStore.getState().byKey[K]!;
    expect(ws.tabs.map((t) => t.id)).toEqual(['t1', 't9']);
  });

  it('adopt 把后端已消失的标签标记退出,而不是悄悄丢弃', () => {
    useTerminalsStore.getState().addTab(K, 't1');
    useTerminalsStore.getState().adopt(K, [{ id: 'other', shell: 'cmd.exe', exit_code: 0 }]);
    const ws = useTerminalsStore.getState().byKey[K]!;
    expect(ws.tabs.find((t) => t.id === 't1')?.exited).toBe(true);
  });

  it('adopt 空列表时只标记已初始化,不新建', () => {
    useTerminalsStore.getState().adopt(K, []);
    const ws = useTerminalsStore.getState().byKey[K]!;
    expect(ws.tabs).toHaveLength(0);
    expect(ws.initialized).toBe(true);
  });

  it('removeTab 回退到最后一个标签', () => {
    const s = useTerminalsStore.getState();
    s.addTab(K, 't1');
    s.addTab(K, 't2');
    useTerminalsStore.getState().removeTab(K, 't2');
    const ws = useTerminalsStore.getState().byKey[K]!;
    expect(ws.activeId).toBe('t1');
    expect(ws.tabs).toHaveLength(1);
  });

  it('removeTab 删光后激活为空', () => {
    useTerminalsStore.getState().addTab(K, 't1');
    useTerminalsStore.getState().removeTab(K, 't1');
    const ws = useTerminalsStore.getState().byKey[K]!;
    expect(ws.activeId).toBeNull();
    expect(ws.tabs).toHaveLength(0);
  });

  it('markExited 只改目标标签', () => {
    const s = useTerminalsStore.getState();
    s.addTab(K, 't1');
    s.addTab(K, 't2');
    useTerminalsStore.getState().markExited(K, 't1', 0);
    const ws = useTerminalsStore.getState().byKey[K]!;
    expect(ws.tabs[0].exited).toBe(true);
    expect(ws.tabs[0].label).toContain('退出');
    expect(ws.tabs[1].exited).toBe(false);
  });

  it('resetKey 清掉某工作区,不影响其他工作区', () => {
    const s = useTerminalsStore.getState();
    s.addTab(K, 't1');
    s.addTab('s:other', 't2');
    useTerminalsStore.getState().resetKey(K);
    expect(useTerminalsStore.getState().byKey[K]).toBeUndefined();
    expect(useTerminalsStore.getState().byKey['s:other']?.tabs).toHaveLength(1);
  });
});

describe('terminals store 极端操作', () => {
  beforeEach(() => {
    useTerminalsStore.setState({ byKey: {} });
  });

  it('连续建 50 个再逐个关闭,激活项始终有效', () => {
    const s = useTerminalsStore.getState();
    for (let i = 0; i < 50; i++) s.addTab(K, `t${i}`);
    expect(useTerminalsStore.getState().byKey[K]!.tabs).toHaveLength(50);

    for (let i = 49; i >= 0; i--) {
      useTerminalsStore.getState().removeTab(K, `t${i}`);
      const ws = useTerminalsStore.getState().byKey[K]!;
      if (ws.tabs.length > 0) {
        expect(ws.tabs.some((t) => t.id === ws.activeId)).toBe(true);
      } else {
        expect(ws.activeId).toBeNull();
      }
    }
  });

  it('重复关闭同一个标签是无害的', () => {
    useTerminalsStore.getState().addTab(K, 't1');
    useTerminalsStore.getState().removeTab(K, 't1');
    useTerminalsStore.getState().removeTab(K, 't1');
    const ws = useTerminalsStore.getState().byKey[K]!;
    expect(ws.tabs).toHaveLength(0);
    expect(ws.activeId).toBeNull();
  });

  it('adopt 遇到重复 id 的存活列表不重复登记', () => {
    useTerminalsStore.getState().adopt(K, [
      { id: 't1', shell: 'powershell.exe', exit_code: null },
      { id: 't1', shell: 'powershell.exe', exit_code: null },
    ]);
    const ws = useTerminalsStore.getState().byKey[K]!;
    expect(ws.tabs.filter((t) => t.id === 't1')).toHaveLength(1);
  });

  it('adopt 全是已退出终端时激活指向最后一个,且不再新建', () => {
    useTerminalsStore.getState().adopt(K, [
      { id: 'a', shell: 'cmd.exe', exit_code: 0 },
      { id: 'b', shell: 'cmd.exe', exit_code: 1 },
    ]);
    const ws = useTerminalsStore.getState().byKey[K]!;
    expect(ws.tabs.every((t) => t.exited)).toBe(true);
    expect(ws.activeId).toBe('b');
    expect(ws.initialized).toBe(true);
  });

  it('反复 adopt 同一批存活终端不产生增长', () => {
    const live = [{ id: 't1', shell: 'powershell.exe', exit_code: null }];
    for (let i = 0; i < 20; i++) {
      useTerminalsStore.getState().adopt(K, live);
    }
    const ws = useTerminalsStore.getState().byKey[K]!;
    expect(ws.tabs).toHaveLength(1);
    expect(ws.counter).toBeLessThanOrEqual(1);
  });

  it('100 个工作区互不串台', () => {
    const s = useTerminalsStore.getState();
    for (let i = 0; i < 100; i++) s.addTab(`s:w${i}`, `t${i}`);
    const byKey = useTerminalsStore.getState().byKey;
    expect(Object.keys(byKey)).toHaveLength(100);
    expect(byKey['s:w0']!.tabs[0].id).toBe('t0');
    expect(byKey['s:w99']!.tabs[0].id).toBe('t99');
  });

  it('resetKey 后重新建终端从 1 号开始编号', () => {
    useTerminalsStore.getState().addTab(K, 't1');
    useTerminalsStore.getState().addTab(K, 't2');
    useTerminalsStore.getState().resetKey(K);
    useTerminalsStore.getState().addTab(K, 't3');
    expect(useTerminalsStore.getState().byKey[K]!.tabs[0].label).toBe('终端 1');
  });

  it('退出标记不会移除标签,用户仍可查看历史', () => {
    useTerminalsStore.getState().addTab(K, 't1');
    useTerminalsStore.getState().markExited(K, 't1', null);
    const ws = useTerminalsStore.getState().byKey[K]!;
    expect(ws.tabs).toHaveLength(1);
    expect(ws.tabs[0].exited).toBe(true);
    expect(ws.tabs[0].label).toContain('退出');
  });

  it('重复收到退出事件(监视线程 + 点停止)只追加一次标记', () => {
    useTerminalsStore.getState().addTab(K, 't1');
    useTerminalsStore.getState().markExited(K, 't1', 0);
    useTerminalsStore.getState().markExited(K, 't1', 0);
    useTerminalsStore.getState().markExited(K, 't1', 0);
    const label = useTerminalsStore.getState().byKey[K]!.tabs[0].label;
    expect(label.split('退出').length - 1).toBe(1);
  });
});
