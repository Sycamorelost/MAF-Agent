import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(() => Promise.resolve(null)),
}));

import { invoke } from '@tauri-apps/api/core';
import {
  gitBlame,
  gitBranchCreate,
  gitCheckout,
  gitCommit,
  gitCommitMessageSuggest,
  gitConflicts,
  gitDiff,
  gitLog,
  gitStage,
  gitStashList,
  gitStashRestore,
  gitStatus,
  gitUnstage,
} from './git';

const mocked = vi.mocked(invoke);

describe('git IPC 封装', () => {
  it('命令名与参数对齐后端(13 个)', () => {
    void gitStatus('s1');
    void gitDiff('s1', 'src/a.ts', true);
    void gitLog('s1');
    void gitStage('s1', ['a.ts']);
    void gitUnstage('s1', ['a.ts']);
    void gitCommit('s1', 'feat: x');
    void gitBranchCreate('s1', 'feature/x', false);
    void gitCheckout('s1', 'main');
    void gitCommitMessageSuggest('s1');
    void gitStashList('s1');
    void gitStashRestore('s1', 2, true);
    void gitBlame('s1', 'src/a.ts');
    void gitConflicts('s1', 'src/a.ts');

    expect(mocked).toHaveBeenNthCalledWith(1, 'git_status', { sessionId: 's1' });
    expect(mocked).toHaveBeenNthCalledWith(2, 'git_diff', {
      sessionId: 's1',
      path: 'src/a.ts',
      staged: true,
    });
    expect(mocked).toHaveBeenNthCalledWith(3, 'git_log', { sessionId: 's1', limit: null });
    expect(mocked).toHaveBeenNthCalledWith(4, 'git_stage', {
      sessionId: 's1',
      paths: ['a.ts'],
    });
    expect(mocked).toHaveBeenNthCalledWith(5, 'git_unstage', {
      sessionId: 's1',
      paths: ['a.ts'],
    });
    expect(mocked).toHaveBeenNthCalledWith(6, 'git_commit', {
      sessionId: 's1',
      message: 'feat: x',
    });
    expect(mocked).toHaveBeenNthCalledWith(7, 'git_branch_create', {
      sessionId: 's1',
      name: 'feature/x',
      checkout: false,
    });
    expect(mocked).toHaveBeenNthCalledWith(8, 'git_checkout', { sessionId: 's1', name: 'main' });
    expect(mocked).toHaveBeenNthCalledWith(9, 'git_commit_message_suggest', { sessionId: 's1' });
    expect(mocked).toHaveBeenNthCalledWith(10, 'git_stash_list', { sessionId: 's1' });
    expect(mocked).toHaveBeenNthCalledWith(11, 'git_stash_restore', {
      sessionId: 's1',
      index: 2,
      drop: true,
    });
    expect(mocked).toHaveBeenNthCalledWith(12, 'git_blame', {
      sessionId: 's1',
      path: 'src/a.ts',
      maxLines: null,
    });
    expect(mocked).toHaveBeenNthCalledWith(13, 'git_conflicts', {
      sessionId: 's1',
      path: 'src/a.ts',
    });
  });

  it('可显式传入日志条数与 blame 行数上限', () => {
    mocked.mockClear();
    void gitLog('s2', 20);
    void gitBlame('s2', 'b.ts', 50);

    expect(mocked).toHaveBeenNthCalledWith(1, 'git_log', { sessionId: 's2', limit: 20 });
    expect(mocked).toHaveBeenNthCalledWith(2, 'git_blame', {
      sessionId: 's2',
      path: 'b.ts',
      maxLines: 50,
    });
  });
});
