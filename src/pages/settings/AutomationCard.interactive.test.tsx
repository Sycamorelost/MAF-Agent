// @vitest-environment jsdom
//! W3 自动化卡交互:读取设置/计划/历史、保存总开关、手动运行。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type {
  AutomationConfig,
  AutomationJob,
  AutomationRun,
  AutomationStatus,
} from '../../lib/ipc/automation';

const mocks = vi.hoisted(() => ({
  settingsGet: vi.fn(),
  settingsSave: vi.fn(),
  jobsList: vi.fn(),
  jobSave: vi.fn(),
  jobDelete: vi.fn(),
  setPaused: vi.fn(),
  runNow: vi.fn(),
  runsList: vi.fn(),
  failedQueue: vi.fn(),
  runCancel: vi.fn(),
  runRetry: vi.fn(),
  status: vi.fn(),
}));

vi.mock('../../lib/ipc/automation', () => ({
  automationSettingsGet: mocks.settingsGet,
  automationSettingsSave: mocks.settingsSave,
  automationJobsList: mocks.jobsList,
  automationJobSave: mocks.jobSave,
  automationJobDelete: mocks.jobDelete,
  automationJobSetPaused: mocks.setPaused,
  automationJobRunNow: mocks.runNow,
  automationRunsList: mocks.runsList,
  automationFailedQueue: mocks.failedQueue,
  automationRunCancel: mocks.runCancel,
  automationRunRetry: mocks.runRetry,
  automationStatus: mocks.status,
}));

import { AutomationCard } from './AutomationCard';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const cfg: AutomationConfig = { enabled: false, notify: true, keep_runs: 50, tick_secs: 20, deadline_notify: true };

const job: AutomationJob = {
  id: 'j1',
  name: '每日扫描',
  kind: 'schedule',
  enabled: true,
  paused: false,
  schedule: '0 9 * * *',
  timezone: 'local',
  watch_dir: '',
  include_glob: '**/*',
  ignore_glob: '',
  debounce_ms: 1500,
  steps: '{"steps":[]}',
  retry_max: 2,
  retry_base_ms: 30000,
  last_run_at: null,
  next_run_at: null,
  created: '2026-12-09T08:00:00+08:00',
  updated: '2026-12-09T08:00:00+08:00',
};

const run: AutomationRun = {
  id: 'r1',
  job_id: 'j1',
  trigger: 'manual',
  status: 'success',
  started_at: '2026-12-09T09:00:00+08:00',
  finished_at: '2026-12-09T09:00:01+08:00',
  duration_ms: 20,
  input: '',
  output: 'ok',
  error: '',
  attempts: 0,
  retry_at: null,
  notified: false,
};

const status: AutomationStatus = {
  enabled: false,
  jobs: 1,
  running: 0,
  watching: 0,
  next_run_at: null,
  failed: 0,
};

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  mocks.settingsGet.mockReset().mockResolvedValue(cfg);
  mocks.settingsSave.mockReset().mockImplementation((next: AutomationConfig) => Promise.resolve(next));
  mocks.jobsList.mockReset().mockResolvedValue([job]);
  mocks.runsList.mockReset().mockResolvedValue([run]);
  mocks.status.mockReset().mockResolvedValue(status);
  mocks.runNow.mockReset().mockResolvedValue('run-2');
  mocks.setPaused.mockReset().mockResolvedValue(undefined);
  mocks.jobDelete.mockReset().mockResolvedValue(undefined);
  mocks.jobSave.mockReset().mockResolvedValue(job);
  mocks.runRetry.mockReset().mockResolvedValue('run-3');
  mocks.runCancel.mockReset().mockResolvedValue(undefined);
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

function button(text: string): HTMLButtonElement {
  const found = [...container.querySelectorAll('button')].find((b) => b.textContent?.trim() === text);
  if (!found) throw new Error(`未找到按钮:${text}`);
  return found;
}

async function renderCard() {
  await act(async () => {
    root.render(<AutomationCard />);
    await Promise.resolve();
    await Promise.resolve();
  });
}

describe('AutomationCard', () => {
  it('加载后展示计划,保存总开关', async () => {
    await renderCard();
    expect(container.textContent).toContain('每日扫描');
    const checkbox = container.querySelector('input[type="checkbox"]') as HTMLInputElement;
    await act(async () => {
      checkbox.click();
      await Promise.resolve();
    });
    await act(async () => {
      button('保存').click();
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(mocks.settingsSave).toHaveBeenCalledTimes(1);
    expect(mocks.settingsSave.mock.calls[0][0]).toMatchObject({ enabled: true });
  });

  it('手动运行计划并刷新历史', async () => {
    await renderCard();
    await act(async () => {
      button('运行').click();
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(mocks.runNow).toHaveBeenCalledWith('j1');
    expect(mocks.runsList).toHaveBeenCalled();
  });
});
