//! W3 本地自动化 IPC:定时/文件触发计划、运行历史与重试。

import { invoke } from '@tauri-apps/api/core';

export type AutomationKind = 'schedule' | 'file';
export type AutomationRunStatus = 'running' | 'success' | 'failed' | 'cancelled';

export interface AutomationJob {
  id: string;
  name: string;
  kind: AutomationKind;
  enabled: boolean;
  paused: boolean;
  schedule: string;
  timezone: string;
  watch_dir: string;
  include_glob: string;
  ignore_glob: string;
  debounce_ms: number;
  steps: string;
  retry_max: number;
  retry_base_ms: number;
  last_run_at: string | null;
  next_run_at: string | null;
  created: string;
  updated: string;
}

export interface AutomationRun {
  id: string;
  job_id: string;
  trigger: string;
  status: AutomationRunStatus;
  started_at: string;
  finished_at: string | null;
  duration_ms: number;
  input: string;
  output: string;
  error: string;
  attempts: number;
  retry_at: string | null;
  notified: boolean;
}

export interface AutomationConfig {
  enabled: boolean;
  notify: boolean;
  keep_runs: number;
  tick_secs: number;
  /** 任务截止提醒(B5):独立于总开关,默认开启。 */
  deadline_notify: boolean;
}

/** 状态卡快照(后端 flatten 了 status 字段)。 */
export interface AutomationStatus {
  enabled: boolean;
  jobs: number;
  running: number;
  watching: number;
  next_run_at: string | null;
  failed: number;
}

export interface AutomationJobInput {
  id?: string;
  name: string;
  kind: AutomationKind;
  enabled: boolean;
  paused: boolean;
  schedule: string;
  timezone: string;
  watch_dir: string;
  include_glob: string;
  ignore_glob: string;
  debounce_ms: number;
  steps: string;
  retry_max: number;
  retry_base_ms: number;
}

export const automationStatus = () => invoke<AutomationStatus>('automation_status');
export const automationJobsList = () => invoke<AutomationJob[]>('automation_jobs_list');
export const automationJobSave = (input: AutomationJobInput) =>
  invoke<AutomationJob>('automation_job_save', { input });
export const automationJobDelete = (id: string) => invoke<void>('automation_job_delete', { id });
export const automationJobSetPaused = (id: string, paused: boolean) =>
  invoke<void>('automation_job_set_paused', { id, paused });
export const automationJobRunNow = (id: string) => invoke<string>('automation_job_run_now', { id });
export const automationRunsList = (jobId?: string, limit = 20) =>
  invoke<AutomationRun[]>('automation_runs_list', { jobId: jobId ?? null, limit });
export const automationFailedQueue = (limit = 20) =>
  invoke<AutomationRun[]>('automation_failed_queue', { limit });
export const automationRunCancel = (runId: string) => invoke<void>('automation_run_cancel', { runId });
export const automationRunRetry = (runId: string) => invoke<string>('automation_run_retry', { runId });
export const automationSettingsGet = () => invoke<AutomationConfig>('automation_settings_get');
export const automationSettingsSave = (config: AutomationConfig) =>
  invoke<AutomationConfig>('automation_settings_save', { config });
