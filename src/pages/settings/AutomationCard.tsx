/** W3 本地自动化卡片:定时/文件触发计划、运行历史、失败重试与系统通知。 */

import { useCallback, useEffect, useState } from 'react';
import {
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
  type AutomationConfig,
  type AutomationJob,
  type AutomationJobInput,
  type AutomationRun,
  type AutomationStatus,
} from '../../lib/ipc/automation';

const RUN_LABEL: Record<string, string> = {
  running: '运行中',
  success: '成功',
  failed: '失败',
  cancelled: '已取消',
};

const TRIGGER_LABEL: Record<string, string> = {
  schedule: '定时',
  catchup: '补跑',
  file: '文件',
  manual: '手动',
  retry: '重试',
};

/** 默认节点:只做本地通知,避免用户新建后产生写操作。 */
const DEFAULT_STEPS = JSON.stringify(
  { steps: [{ type: 'notify', text: '${job} 完成:${count} 个文件' }] },
  null,
  2,
);

function errText(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

function timeText(iso: string | null | undefined): string {
  if (!iso) return '—';
  return iso.replace('T', ' ').slice(0, 19);
}

export interface AutomationCardViewProps {
  cfg: AutomationConfig | null;
  jobs: AutomationJob[];
  runs: AutomationRun[];
  status: AutomationStatus | null;
  busy?: string | null;
  error?: string | null;
  message?: string | null;
  form?: Partial<AutomationJobInput>;
  onForm?: (patch: Partial<AutomationJobInput>) => void;
  onToggleEnabled?: (enabled: boolean) => void;
  onToggleNotify?: (notify: boolean) => void;
  onToggleDeadlineNotify?: (deadlineNotify: boolean) => void;
  onSaveConfig?: () => void;
  onCreate?: () => void;
  onRun?: (id: string) => void;
  onPause?: (job: AutomationJob) => void;
  onDelete?: (id: string) => void;
  onRetry?: (id: string) => void;
  onCancel?: (id: string) => void;
}

/** 纯展示部分(便于静态渲染测试)。 */
export function AutomationCardView({
  cfg,
  jobs,
  runs,
  status,
  busy = null,
  error = null,
  message = null,
  form = {},
  onForm,
  onToggleEnabled,
  onToggleNotify,
  onToggleDeadlineNotify,
  onSaveConfig,
  onCreate,
  onRun,
  onPause,
  onDelete,
  onRetry,
  onCancel,
}: AutomationCardViewProps) {
  const kind = form.kind ?? 'schedule';
  return (
    <div className="set-card">
      <div className="set-card-h">
        本地自动化
        <span className="st">{status ? `${status.jobs} 个计划 · ${status.watching} 个监听` : '读取中…'}</span>
      </div>
      <div className="set-card-b">
        <p className="set-desc">
          在本地按 cron 定时或监听工作区文件变化,依次执行「扫描目录 / 写入笔记 / 通知」节点;
          失败按指数退避重试并进入失败队列。默认关闭,不联网、不上传。
        </p>
        {status && status.enabled && (
          <div className="set-hint">
            运行中 {status.running} 个 · 失败待处理 {status.failed} 个 · 下次:
            {timeText(status.next_run_at)}
          </div>
        )}
        {error && <div className="set-hint">操作失败:{error}</div>}
        {message && <div className="set-hint">{message}</div>}

        {cfg && (
          <div className="set-row">
            <div className="lbl">总开关</div>
            <div>
              <label>
                <input
                  type="checkbox"
                  checked={cfg.enabled}
                  onChange={(e) => onToggleEnabled?.(e.target.checked)}
                />{' '}
                启用自动化
              </label>
              <label style={{ marginLeft: 12 }}>
                <input
                  type="checkbox"
                  checked={cfg.notify}
                  onChange={(e) => onToggleNotify?.(e.target.checked)}
                />{' '}
                失败/补跑时发系统通知
              </label>
              <label style={{ marginLeft: 12 }}>
                <input
                  type="checkbox"
                  checked={cfg.deadline_notify}
                  onChange={(e) => onToggleDeadlineNotify?.(e.target.checked)}
                />{' '}
                任务到期前 15 分钟发提醒(独立于总开关)
              </label>
              <button className="btn" style={{ marginLeft: 12 }} onClick={onSaveConfig}>
                保存
              </button>
            </div>
          </div>
        )}

        <div className="set-row">
          <div className="lbl">计划</div>
          <div>
            {jobs.length === 0 && <div className="set-desc">还没有计划。在下方新建一个。</div>}
            {jobs.map((j) => (
              <div key={j.id} className="set-desc" style={{ marginBottom: 6 }}>
                <b>{j.name}</b>
                <span className="st" style={{ marginLeft: 8 }}>
                  {j.kind === 'schedule' ? `cron ${j.schedule}` : `文件 ${j.watch_dir}`}
                </span>
                {j.paused && <span className="st"> · 已暂停</span>}
                {!j.enabled && <span className="st"> · 已停用</span>}
                <span className="st"> · 上次 {timeText(j.last_run_at)}</span>
                <span className="st"> · 下次 {timeText(j.next_run_at)}</span>
                <span style={{ marginLeft: 8 }}>
                  <button className="btn" disabled={busy === j.id} onClick={() => onRun?.(j.id)}>
                    运行
                  </button>
                  <button className="btn" style={{ marginLeft: 6 }} onClick={() => onPause?.(j)}>
                    {j.paused ? '恢复' : '暂停'}
                  </button>
                  <button className="btn-ghost" style={{ marginLeft: 6 }} onClick={() => onDelete?.(j.id)}>
                    删除
                  </button>
                </span>
              </div>
            ))}
          </div>
        </div>

        <details style={{ marginTop: 8 }}>
          <summary className="set-desc">新建计划</summary>
          <div className="set-row">
            <span className="lbl">名称</span>
            <input
              style={{ flex: 1 }}
              value={form.name ?? ''}
              placeholder="例如:每日扫描工作区"
              onChange={(e) => onForm?.({ name: e.target.value })}
            />
          </div>
          <div className="set-row">
            <span className="lbl">触发</span>
            <select
              value={kind}
              onChange={(e) => onForm?.({ kind: e.target.value as AutomationJobInput['kind'] })}
            >
              <option value="schedule">cron 定时</option>
              <option value="file">文件变化</option>
            </select>
            {kind === 'schedule' ? (
              <>
                <input
                  style={{ width: 130, marginLeft: 8 }}
                  value={form.schedule ?? ''}
                  placeholder="0 9 * * *"
                  onChange={(e) => onForm?.({ schedule: e.target.value })}
                />
                <input
                  style={{ width: 90, marginLeft: 8 }}
                  value={form.timezone ?? ''}
                  placeholder="local"
                  onChange={(e) => onForm?.({ timezone: e.target.value })}
                />
              </>
            ) : (
              <input
                style={{ flex: 1, marginLeft: 8 }}
                value={form.watch_dir ?? ''}
                placeholder="工作区内的绝对路径"
                onChange={(e) => onForm?.({ watch_dir: e.target.value })}
              />
            )}
          </div>
          <div className="set-row">
            <span className="lbl">节点</span>
            <textarea
              style={{ flex: 1, minHeight: 84, fontFamily: 'var(--font-mono)' }}
              value={form.steps ?? DEFAULT_STEPS}
              onChange={(e) => onForm?.({ steps: e.target.value })}
            />
          </div>
          <div className="set-desc">
            {
              '节点类型:scan_dir(dir,glob) / append_note(title,body) / notify(text) / model(provider,model,prompt,max_tokens?,note_title?);变量 ${date}、${files}、${count}、${model_output}。模型节点需联网,单次上限 4096 tokens。'
            }
          </div>
          <div className="mcp-foot" style={{ marginTop: 8 }}>
            <button className="btn-primary" disabled={busy === 'create'} onClick={onCreate}>
              {busy === 'create' ? '正在创建…' : '创建计划'}
            </button>
          </div>
        </details>

        <div className="set-row" style={{ marginTop: 10 }}>
          <div className="lbl">运行历史</div>
          <div>
            {runs.length === 0 && <div className="set-desc">还没有运行记录。</div>}
            {runs.map((r) => (
              <div key={r.id} className="set-desc" style={{ marginBottom: 4 }}>
                <span className="st">{RUN_LABEL[r.status] ?? r.status}</span>
                <span className="st"> · {TRIGGER_LABEL[r.trigger] ?? r.trigger}</span>
                <span className="st"> · {timeText(r.started_at)}</span>
                <span className="st"> · {r.duration_ms} ms</span>
                {r.error && <span style={{ color: 'var(--err)' }}> · {r.error.slice(0, 120)}</span>}
                {(r.status === 'failed' || r.status === 'cancelled') && (
                  <button className="btn" style={{ marginLeft: 6 }} onClick={() => onRetry?.(r.id)}>
                    重试
                  </button>
                )}
                {(r.status === 'running' || r.status === 'failed') && (
                  <button className="btn-ghost" style={{ marginLeft: 6 }} onClick={() => onCancel?.(r.id)}>
                    {r.status === 'running' ? '取消' : '停止重试'}
                  </button>
                )}
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

/** 设置页入口:所有数据与执行都在本地。 */
export function AutomationCard() {
  const [cfg, setCfg] = useState<AutomationConfig | null>(null);
  const [jobs, setJobs] = useState<AutomationJob[]>([]);
  const [runs, setRuns] = useState<AutomationRun[]>([]);
  const [status, setStatus] = useState<AutomationStatus | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [form, setForm] = useState<Partial<AutomationJobInput>>({
    kind: 'schedule',
    schedule: '0 9 * * *',
    timezone: 'local',
    steps: DEFAULT_STEPS,
  });

  const load = useCallback(async () => {
    const [nextCfg, nextJobs, nextRuns, nextStatus] = await Promise.all([
      automationSettingsGet(),
      automationJobsList(),
      automationRunsList(undefined, 20),
      automationStatus(),
    ]);
    setCfg(nextCfg);
    setJobs(nextJobs);
    setRuns(nextRuns);
    setStatus(nextStatus);
  }, []);

  useEffect(() => {
    let cancelled = false;
    void load().catch((err: unknown) => {
      if (!cancelled) setError(errText(err));
    });
    return () => {
      cancelled = true;
    };
  }, [load]);

  async function guard(key: string, fn: () => Promise<void>) {
    setBusy(key);
    setError(null);
    try {
      await fn();
      await load();
    } catch (err) {
      setError(errText(err));
    } finally {
      setBusy(null);
    }
  }

  async function saveConfig() {
    if (!cfg) return;
    await guard('cfg', async () => {
      setCfg(await automationSettingsSave(cfg));
      setMessage(cfg.enabled ? '自动化已启用' : '自动化已关闭');
    });
  }

  async function create() {
    const input: AutomationJobInput = {
      name: form.name ?? '',
      kind: form.kind ?? 'schedule',
      enabled: true,
      paused: false,
      schedule: form.schedule ?? '0 9 * * *',
      timezone: form.timezone || 'local',
      watch_dir: form.watch_dir ?? '',
      include_glob: form.include_glob ?? '**/*',
      ignore_glob: form.ignore_glob ?? '',
      debounce_ms: form.debounce_ms ?? 1500,
      steps: form.steps ?? DEFAULT_STEPS,
      retry_max: form.retry_max ?? 2,
      retry_base_ms: form.retry_base_ms ?? 30000,
    };
    await guard('create', async () => {
      await automationJobSave(input);
      setMessage(`已创建计划:${input.name}`);
      setForm({ ...form, name: '' });
    });
  }

  return (
    <AutomationCardView
      cfg={cfg}
      jobs={jobs}
      runs={runs}
      status={status}
      busy={busy}
      error={error}
      message={message}
      form={form}
      onForm={(patch) => setForm((cur) => ({ ...cur, ...patch }))}
      onToggleEnabled={(enabled) => cfg && setCfg({ ...cfg, enabled })}
      onToggleNotify={(notify) => cfg && setCfg({ ...cfg, notify })}
      onToggleDeadlineNotify={(deadline_notify) => cfg && setCfg({ ...cfg, deadline_notify })}
      onSaveConfig={() => void saveConfig()}
      onCreate={() => void create()}
      onRun={(id) =>
        void guard(id, async () => {
          await automationJobRunNow(id);
          setMessage('已手动触发运行');
        })
      }
      onPause={(job) => void guard(job.id, () => automationJobSetPaused(job.id, !job.paused))}
      onDelete={(id) => void guard(id, () => automationJobDelete(id))}
      onRetry={(id) =>
        void guard(id, async () => {
          await automationRunRetry(id);
          setMessage('已重新排队');
        })
      }
      onCancel={(id) => void guard(id, () => automationRunCancel(id))}
    />
  );
}
