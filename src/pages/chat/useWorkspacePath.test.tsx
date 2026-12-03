// @vitest-environment jsdom
//! 工作区路径来源的冻结测试:项目会话必须拿到项目绑定目录,普通会话为 null。
//! 这是「项目画像/验证/开发服务器」能否工作的前置条件。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const listProjectsMock = vi.fn();
vi.mock('../../lib/ipc/projects', () => ({
  listProjects: () => listProjectsMock(),
}));

import { useWorkspacePath } from '../../lib/useWorkspacePath';
import { useSessionsStore } from '../../stores/sessions';
import type { SessionRow } from '../../lib/ipc/types';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const session = (over: Partial<SessionRow>): SessionRow =>
  ({ id: 's1', project_id: null, title: 't', ...over }) as SessionRow;

function Probe({ sid }: { sid: string }) {
  const path = useWorkspacePath(sid);
  return <div data-testid="out">{path ?? 'null'}</div>;
}

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  listProjectsMock.mockReset();
  listProjectsMock.mockResolvedValue([
    { id: 'p1', name: 'myAgent', path: 'D:/MyProject/myAgent' },
  ]);
  useSessionsStore.setState({
    sessions: [session({ id: 's1', project_id: 'p1' }), session({ id: 's2', project_id: null })],
    archived: [],
  });
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

const render = async (sid: string) => {
  await act(() => {
    root.render(<Probe sid={sid} />);
    return Promise.resolve();
  });
  await act(() => Promise.resolve().then(() => Promise.resolve()));
  return container.querySelector('[data-testid="out"]')?.textContent;
};

describe('useWorkspacePath', () => {
  it('项目会话返回项目绑定目录', async () => {
    expect(await render('s1')).toBe('D:/MyProject/myAgent');
  });

  it('普通会话返回 null,且不查项目列表', async () => {
    expect(await render('s2')).toBe('null');
    expect(listProjectsMock).not.toHaveBeenCalled();
  });

  it('项目已被删除时返回 null(不猜路径)', async () => {
    useSessionsStore.setState({ sessions: [session({ id: 's9', project_id: 'gone' })], archived: [] });
    expect(await render('s9')).toBe('null');
  });

  it('项目列表读取失败时返回 null', async () => {
    listProjectsMock.mockRejectedValue(new Error('ipc down'));
    expect(await render('s1')).toBe('null');
  });
});
