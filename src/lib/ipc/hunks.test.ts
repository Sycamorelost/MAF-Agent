import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(() => Promise.resolve(null)),
}));

import { invoke } from '@tauri-apps/api/core';
import { hunkApply, hunkLog, hunkReview, hunkUndo } from './hunks';

const mocked = vi.mocked(invoke);

describe('hunks IPC 封装', () => {
  it('命令名与参数对齐后端', () => {
    void hunkReview('cp1', 'src/a.ts');
    void hunkApply('cp1', 'src/a.ts', ['c0', 'c2']);
    void hunkUndo('log1');
    void hunkLog();
    void hunkLog('s1');

    expect(mocked).toHaveBeenNthCalledWith(1, 'hunk_review', {
      checkpointId: 'cp1',
      path: 'src/a.ts',
    });
    expect(mocked).toHaveBeenNthCalledWith(2, 'hunk_apply', {
      checkpointId: 'cp1',
      path: 'src/a.ts',
      reject: ['c0', 'c2'],
    });
    expect(mocked).toHaveBeenNthCalledWith(3, 'hunk_undo', { logId: 'log1' });
    expect(mocked).toHaveBeenNthCalledWith(4, 'hunk_log', { sessionId: null });
    expect(mocked).toHaveBeenNthCalledWith(5, 'hunk_log', { sessionId: 's1' });
  });
});
