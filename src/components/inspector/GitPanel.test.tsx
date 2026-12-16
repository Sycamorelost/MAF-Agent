// @vitest-environment jsdom
//! D-03 Git 面板:非仓库降级、批量暂存、生成提交信息、冲突解释写草稿。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../../lib/ipc/git', () => ({
  gitStatus: vi.fn(),
  gitDiff: vi.fn(),
  gitLog: vi.fn(),
  gitStage: vi.fn(),
  gitUnstage: vi.fn(),
  gitCommit: vi.fn(),
  gitBranchCreate: vi.fn(),
  gitCheckout: vi.fn(),
  gitCommitMessageSuggest: vi.fn(),
  gitStashList: vi.fn(),
  gitStashRestore: vi.fn(),
  gitBlame: vi.fn(),
  gitConflicts: vi.fn(),
}));

import {
  gitCommitMessageSuggest,
  gitConflicts,
  gitDiff,
  gitStage,
  gitStatus,
  gitStashList,
  type GitFileDiff,
  type GitFileEntry,
  type GitRepoStatus,
} from '../../lib/ipc/git';
import { GitPanel } from './GitPanel';
import { readComposerDraft, writeComposerDraft } from '../../stores/composerDrafts';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const file = (path: string, extra: Partial<GitFileEntry> = {}): GitFileEntry => ({
  path,
  orig_path: null,
  index_status: 'M',
  worktree_status: '.',
  conflict: false,
  ...extra,
});

const repoStatus = (over: Partial<GitRepoStatus> = {}): GitRepoStatus => ({
  available: true,
  is_repo: true,
  root: 'D:/repo',
  branch: 'main',
  detached: false,
  ahead: 2,
  behind: 1,
  staged: [],
  unstaged: [],
  untracked: [],
  conflicted: [],
  message: null,
  ...over,
});

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  vi.mocked(gitStashList).mockResolvedValue([]);
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  writeComposerDraft('s1', { text: '', attachments: [] });
  vi.clearAllMocks();
});

async function mount() {
  await act(async () => {
    root.render(<GitPanel sessionId="s1" />);
    await Promise.resolve();
  });
  await act(async () => {
    await Promise.resolve();
  });
}

function button(text: string): HTMLButtonElement {
  const found = [...container.querySelectorAll('button')].find((b) => (b.textContent ?? '').includes(text));
  if (!found) throw new Error(`找不到按钮:${text}`);
  return found;
}

describe('GitPanel', () => {
  it('非仓库只显示降级说明,不渲染文件组', async () => {
    vi.mocked(gitStatus).mockResolvedValue({
      ...repoStatus({ is_repo: false, available: false, branch: '' }),
      message: '当前目录不是 Git 仓库',
    });
    await mount();

    expect(container.textContent).toContain('当前目录不是 Git 仓库');
    expect(container.textContent).not.toContain('已暂存');
    expect(container.querySelectorAll('.git-check')).toHaveLength(0);
  });

  it('显示分支与 ahead/behind,勾选后批量暂存', async () => {
    vi.mocked(gitStatus).mockResolvedValue(
      repoStatus({ unstaged: [file('src/a.ts', { index_status: '.', worktree_status: 'M' })] }),
    );
    vi.mocked(gitStage).mockResolvedValue(undefined);
    await mount();

    expect(container.textContent).toContain('main');
    expect(container.textContent).toContain('↑2 ↓1');
    expect(container.textContent).toContain('src/a.ts');

    const check = container.querySelector('input[aria-label="选择 src/a.ts"]') as HTMLInputElement;
    act(() => {
      check.click();
    });
    await act(async () => {
      button('暂存').click();
      await Promise.resolve();
    });

    expect(gitStage).toHaveBeenCalledWith('s1', ['src/a.ts']);
  });

  it('生成信息写入提交框', async () => {
    vi.mocked(gitStatus).mockResolvedValue(repoStatus({ staged: [file('src/a.ts', { index_status: 'M' })] }));
    vi.mocked(gitCommitMessageSuggest).mockResolvedValue('feat: 更新 src/a.ts');
    await mount();

    await act(async () => {
      button('生成信息').click();
      await Promise.resolve();
    });

    const input = container.querySelector('.git-commit-input') as HTMLTextAreaElement;
    expect(input.value).toBe('feat: 更新 src/a.ts');
  });

  it('冲突文件可查看冲突块并写入草稿', async () => {
    vi.mocked(gitStatus).mockResolvedValue(
      repoStatus({
        conflicted: [file('src/c.ts', { conflict: true, index_status: 'U', worktree_status: 'U' })],
      }),
    );
    const diff: GitFileDiff = {
      path: 'src/c.ts',
      old_path: null,
      binary: false,
      truncated: false,
      additions: 1,
      deletions: 1,
      hunks: [],
      note: '没有可展示的差异',
    };
    vi.mocked(gitDiff).mockResolvedValue(diff);
    vi.mocked(gitConflicts).mockResolvedValue([
      { start_line: 1, end_line: 5, ours: 'ours()', theirs: 'theirs()' },
    ]);
    const updated = vi.fn();
    window.addEventListener('composer-draft-updated', updated);
    await mount();

    await act(async () => {
      button('src/c.ts').click();
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(gitDiff).toHaveBeenCalledWith('s1', 'src/c.ts', false);
    expect(gitConflicts).toHaveBeenCalledWith('s1', 'src/c.ts');
    expect(container.textContent).toContain('冲突 1');

    act(() => {
      button('让 AI 解释').click();
    });

    expect(readComposerDraft('s1').text).toContain('src/c.ts');
    expect(readComposerDraft('s1').text).toContain('theirs()');
    expect(updated).toHaveBeenCalled();
    window.removeEventListener('composer-draft-updated', updated);
  });
});
