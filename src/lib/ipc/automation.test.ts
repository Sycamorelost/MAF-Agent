import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(() => Promise.resolve(null)),
}));

import { invoke } from '@tauri-apps/api/core';
import {
  automationFailedQueue,
  automationJobDelete,
  automationJobRunNow,
  automationJobSave,
  automationJobSetPaused,
  automationJobsList,
  automationRunCancel,
  automationRunRetry,
  automationRunsList,
  automationSettingsGet,
  automationSettingsSave,
  automationStatus,
  type AutomationJobInput,
} from './automation';

const mocked = vi.mocked(invoke);

describe('automation IPC 封装', () => {
  it('计划与设置的命令名与参数对齐后端', () => {
    void automationStatus();
    void automationJobsList();
    const input = { name: 'n', kind: 'schedule', steps: '{"steps":[]}' } as AutomationJobInput;
    void automationJobSave(input);
    void automationJobDelete('j1');
    void automationJobSetPaused('j1', true);
    void automationJobRunNow('j1');
    void automationRunsList('j1', 5);
    void automationFailedQueue(3);
    void automationRunCancel('r1');
    void automationRunRetry('r1');
    void automationSettingsGet();
    void automationSettingsSave({ enabled: true, notify: false, keep_runs: 10, tick_secs: 30, deadline_notify: true });

    expect(mocked).toHaveBeenNthCalledWith(1, 'automation_status');
    expect(mocked).toHaveBeenNthCalledWith(2, 'automation_jobs_list');
    expect(mocked).toHaveBeenNthCalledWith(3, 'automation_job_save', { input });
    expect(mocked).toHaveBeenNthCalledWith(4, 'automation_job_delete', { id: 'j1' });
    expect(mocked).toHaveBeenNthCalledWith(5, 'automation_job_set_paused', {
      id: 'j1',
      paused: true,
    });
    expect(mocked).toHaveBeenNthCalledWith(6, 'automation_job_run_now', { id: 'j1' });
    expect(mocked).toHaveBeenNthCalledWith(7, 'automation_runs_list', {
      jobId: 'j1',
      limit: 5,
    });
    expect(mocked).toHaveBeenNthCalledWith(8, 'automation_failed_queue', { limit: 3 });
    expect(mocked).toHaveBeenNthCalledWith(9, 'automation_run_cancel', { runId: 'r1' });
    expect(mocked).toHaveBeenNthCalledWith(10, 'automation_run_retry', { runId: 'r1' });
    expect(mocked).toHaveBeenNthCalledWith(11, 'automation_settings_get');
    expect(mocked).toHaveBeenNthCalledWith(12, 'automation_settings_save', {
      config: { enabled: true, notify: false, keep_runs: 10, tick_secs: 30, deadline_notify: true },
    });
  });

  it('不传计划 id 时显式发送 null(避免 undefined 被忽略)', () => {
    mocked.mockClear();
    void automationRunsList(undefined, 20);
    expect(mocked).toHaveBeenCalledWith('automation_runs_list', { jobId: null, limit: 20 });
  });
});
