import { describe, expect, it } from 'vitest';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { AutomationCardView } from './AutomationCard';
import type {
  AutomationConfig,
  AutomationJob,
  AutomationRun,
  AutomationStatus,
} from '../../lib/ipc/automation';

const cfg: AutomationConfig = { enabled: false, notify: true, keep_runs: 50, tick_secs: 20, deadline_notify: true };

function job(over: Partial<AutomationJob> = {}): AutomationJob {
  return {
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
    last_run_at: '2026-12-09T09:00:00+08:00',
    next_run_at: '2026-12-10T09:00:00+08:00',
    created: '2026-12-09T08:00:00+08:00',
    updated: '2026-12-09T08:00:00+08:00',
    ...over,
  };
}

function run(over: Partial<AutomationRun> = {}): AutomationRun {
  return {
    id: 'r1',
    job_id: 'j1',
    trigger: 'schedule',
    status: 'failed',
    started_at: '2026-12-09T09:00:00+08:00',
    finished_at: '2026-12-09T09:00:01+08:00',
    duration_ms: 1200,
    input: '',
    output: '',
    error: '目录不存在',
    attempts: 0,
    retry_at: null,
    notified: false,
    ...over,
  };
}

function render(over: Partial<Parameters<typeof AutomationCardView>[0]> = {}) {
  return renderToStaticMarkup(
    createElement(AutomationCardView, {
      cfg,
      jobs: [],
      runs: [],
      status: null,
      ...over,
    }),
  );
}

describe('AutomationCardView', () => {
  it('展示本地自动化边界与默认关闭说明', () => {
    const html = render();
    expect(html).toContain('本地自动化');
    expect(html).toContain('默认关闭');
    expect(html).toContain('系统通知');
    expect(html).toContain('新建计划');
  });

  it('展示计划状态、下次时间与运行历史', () => {
    const status: AutomationStatus = {
      enabled: true,
      jobs: 1,
      running: 1,
      watching: 0,
      next_run_at: '2026-12-10T09:00:00+08:00',
      failed: 1,
    };
    const html = render({ status, jobs: [job()], runs: [run()] });
    expect(html).toContain('每日扫描');
    expect(html).toContain('cron 0 9 * * *');
    expect(html).toContain('2026-12-10 09:00:00');
    expect(html).toContain('失败');
    expect(html).toContain('目录不存在');
    expect(html).toContain('重试');
  });

  it('文件触发显示监听目录,错误可读', () => {
    const html = render({
      jobs: [job({ kind: 'file', watch_dir: 'D:/work/proj', paused: true })],
      error: '监听目录必须在工作区内',
    });
    expect(html).toContain('文件 D:/work/proj');
    expect(html).toContain('已暂停');
    expect(html).toContain('监听目录必须在工作区内');
  });
});
