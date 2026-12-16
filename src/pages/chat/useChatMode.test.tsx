// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ChatMode, SessionRow } from '../../lib/ipc';
import { useModeStore } from '../../stores/mode';
import { useChatRunsStore } from '../../stores/chatRuns';
import { useChatMode } from './useChatMode';

const fsPickWorkspaceDir = vi.hoisted(() => vi.fn());
const listProjects = vi.hoisted(() => vi.fn());
const createProject = vi.hoisted(() => vi.fn());
const setSessionMode = vi.hoisted(() => vi.fn());
const setSessionPlanMode = vi.hoisted(() => vi.fn());
const setSessionProject = vi.hoisted(() => vi.fn());

vi.mock('../../lib/ipc', () => ({
  fsPickWorkspaceDir,
  listProjects,
  createProject,
  setSessionMode,
  setSessionPlanMode,
  setSessionProject,
}));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function session(overrides: Partial<SessionRow> = {}): SessionRow {
  return {
    id: 's1',
    title: '会话',
    created: '2026-12-07T00:00:00Z',
    updated: '2026-12-07T00:00:00Z',
    model_id: null,
    memory_version: 1,
    system_prompt: null,
    max_context_messages: 0,
    web_search_enabled: false,
    memory_injection_strategy: 'full',
    agent_id: null,
    active_branch: 'main',
    workbench_mode: 'chat',
    permission_mode: 'ask',
    project_id: null,
    archived: false,
    mode: '',
    plan_mode: false,
    pinned: false,
    tags: '',
    ...overrides,
  };
}

let root: Root | null = null;
let current: {
  mode: ChatMode;
  changeMode: (m: ChatMode) => Promise<void>;
  planMode: boolean;
  changePlanMode: (v: boolean) => Promise<void>;
} | null = null;

function Host({ id, row }: { id: string; row: SessionRow }) {
  current = useChatMode(id, row);
  return null;
}

function mount(row: SessionRow) {
  const container = document.createElement('div');
  root = createRoot(container);
  act(() => {
    root?.render(<Host id={row.id} row={row} />);
  });
}

beforeEach(() => {
  useModeStore.setState({ bySession: {} });
  fsPickWorkspaceDir.mockReset();
  listProjects.mockReset().mockResolvedValue([]);
  createProject.mockReset().mockResolvedValue({ id: 'p-new', path: 'D:\\work' });
  setSessionMode.mockReset().mockResolvedValue(undefined);
  setSessionPlanMode.mockReset().mockResolvedValue(undefined);
  setSessionProject.mockReset().mockResolvedValue(undefined);
});

afterEach(() => {
  act(() => {
    root?.unmount();
  });
  root = null;
  current = null;
});

describe('useChatMode', () => {
  it('无工作区切 Task 时先选目录并绑定项目', async () => {
    fsPickWorkspaceDir.mockResolvedValue('D:\\work');
    mount(session());
    expect(current?.mode).toBe('chat');

    await act(async () => {
      await current?.changeMode('task');
    });

    expect(fsPickWorkspaceDir).toHaveBeenCalledTimes(1);
    expect(createProject).toHaveBeenCalledWith('', 'D:\\work');
    expect(setSessionProject).toHaveBeenCalledWith('s1', 'p-new');
    expect(setSessionMode).toHaveBeenCalledWith('s1', 'task');
    expect(current?.mode).toBe('task');
  });

  it('复用同路径已有项目,不重复创建', async () => {
    fsPickWorkspaceDir.mockResolvedValue('\\\\?\\D:\\work');
    listProjects.mockResolvedValue([{ id: 'p-exist', path: 'D:\\work' }]);
    mount(session());

    await act(async () => {
      await current?.changeMode('task');
    });

    expect(createProject).not.toHaveBeenCalled();
    expect(setSessionProject).toHaveBeenCalledWith('s1', 'p-exist');
    expect(current?.mode).toBe('task');
  });

  it('用户取消目录选择则保持 Chat 不切换', async () => {
    fsPickWorkspaceDir.mockResolvedValue(null);
    mount(session());

    await act(async () => {
      await current?.changeMode('task');
    });

    expect(setSessionMode).not.toHaveBeenCalled();
    expect(setSessionProject).not.toHaveBeenCalled();
    expect(current?.mode).toBe('chat');
  });

  it('已绑定工作区时直接切换,不弹目录选择', async () => {
    mount(session({ project_id: 'p-1', mode: 'chat' }));
    expect(current?.mode).toBe('chat');

    await act(async () => {
      await current?.changeMode('task');
    });

    expect(fsPickWorkspaceDir).not.toHaveBeenCalled();
    expect(setSessionMode).toHaveBeenCalledWith('s1', 'task');
    expect(current?.mode).toBe('task');
  });

  it('切换计划模式写入会话', async () => {
    mount(session({ mode: 'task', project_id: 'p-1', plan_mode: false }));
    expect(current?.planMode).toBe(false);

    await act(async () => {
      await current?.changePlanMode(true);
    });

    expect(setSessionPlanMode).toHaveBeenCalledWith('s1', true);
  });

  it('计划模式值未变化时不重复写入', async () => {
    mount(session({ mode: 'task', project_id: 'p-1', plan_mode: true }));

    await act(async () => {
      await current?.changePlanMode(true);
    });

    expect(setSessionPlanMode).not.toHaveBeenCalled();
  });

  it('计划模式写入失败时保留原状态并提示', async () => {
    setSessionPlanMode.mockRejectedValue(new Error('db down'));
    mount(session({ mode: 'task', project_id: 'p-1', plan_mode: false }));

    await act(async () => {
      await current?.changePlanMode(true);
    });

    expect(useChatRunsStore.getState().bySession['s1']?.error).toBe('计划模式切换未保存，请重试');
  });
});
