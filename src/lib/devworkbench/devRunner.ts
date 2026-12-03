//! M5 开发服务器就绪判定与脚本选择 —— 纯逻辑,可测。
//!
//! 核心不变量(§8.3):
//! - 禁止固定 sleep 后声称成功 → 必须轮询 HTTP 健康检查
//! - 进程输出中的 URL 只作辅助,不作为就绪证据
//! - 端口冲突时健康检查失败即暴露,不静默切换端口

import type { AppInfo, ProjectProfile } from './types';
import { sleep, type TimerLike } from './timer';

export interface ProbeResult {
  ok: boolean;
  status?: number;
  latencyMs?: number;
  error?: string;
}

export type ProbeFn = (url: string) => Promise<ProbeResult>;

export interface WaitReadyOptions {
  /** 总超时(ms),默认 30s */
  timeoutMs?: number;
  /** 首次轮询间隔(ms),默认 500 */
  intervalMs?: number;
  /** 间隔增长系数,默认 1.4(上限 3000ms) */
  backoff?: number;
  /** 最大尝试次数,默认 30 */
  maxAttempts?: number;
  /** 注入的定时器(测试用),默认全局 setTimeout */
  timer?: TimerLike;
}

export interface WaitReadyResult {
  ok: boolean;
  attempts: number;
  elapsedMs: number;
  lastProbe?: ProbeResult;
  reason?: string;
}

/**
 * 轮询健康检查直到就绪或超时。不做固定 sleep。
 * 第一次立即探测,之后按退避间隔轮询。
 */
export async function waitForDevServerReady(
  probe: ProbeFn,
  url: string,
  opts: WaitReadyOptions = {},
): Promise<WaitReadyResult> {
  const timeoutMs = opts.timeoutMs ?? 30_000;
  let interval = opts.intervalMs ?? 500;
  const backoff = opts.backoff ?? 1.4;
  const maxAttempts = opts.maxAttempts ?? 30;
  const start = Date.now();
  let attempts = 0;
  let last: ProbeResult | undefined;

  while (attempts < maxAttempts) {
    attempts += 1;
    try {
      last = await probe(url);
    } catch (e) {
      last = { ok: false, error: e instanceof Error ? e.message : String(e) };
    }
    if (last.ok) {
      return {
        ok: true,
        attempts,
        elapsedMs: Date.now() - start,
        lastProbe: last,
      };
    }
    const elapsed = Date.now() - start;
    if (elapsed >= timeoutMs) {
      break;
    }
    // 退避等待,但不超过剩余超时
    const remaining = timeoutMs - elapsed;
    const wait = Math.min(interval, remaining, 3000);
    if (wait <= 0) break;
    await sleep(wait, opts.timer);
    interval = Math.min(interval * backoff, 3000);
  }

  return {
    ok: false,
    attempts,
    elapsedMs: Date.now() - start,
    lastProbe: last,
    reason: last?.error
      ? `健康检查失败: ${last.error}`
      : `超时未就绪:${attempts} 次探测,${timeoutMs}ms`,
  };
}

/** 从画像挑选 dev 脚本:优先级 dev > start,优先根应用。 */
export function pickDevScript(profile: ProjectProfile): {
  command: string | null;
  port: number | null;
  appDir: string;
} {
  // 根应用优先
  const root = profile.apps.find((a) => a.dir === '.') ?? profile.apps[0];
  if (!root) return { command: null, port: null, appDir: '.' };
  const scripts = root.scripts;
  const cmd = scripts.dev ?? scripts.start ?? null;
  return { command: cmd, port: root.port ?? null, appDir: root.dir };
}

/** 生成探针对应的本地 URL(仅回环)。 */
export function buildProbeUrl(port: number, path = '/'): string {
  const p = path.startsWith('/') ? path : `/${path}`;
  return `http://127.0.0.1:${port}${p}`;
}

/** 挑选要启动的应用:根应用优先,没有根应用时用第一个。 */
export function pickDevApp(profile: ProjectProfile): {
  app: AppInfo | null;
  command: string | null;
  port: number | null;
  appDir: string;
} {
  const app = profile.apps.find((a) => a.dir === '.') ?? profile.apps[0] ?? null;
  if (!app) return { app: null, command: null, port: null, appDir: '.' };
  return {
    app,
    command: app.scripts.dev ?? app.scripts.start ?? null,
    port: app.port ?? null,
    appDir: app.dir,
  };
}

/**
 * 把应用相对目录拼到工作区根上。
 * 拒绝绝对路径与 `..`,避免画像里的异常值把 dev server 启动到工作区外。
 */
export function resolveAppCwd(root: string, appDir: string): string {
  const raw = (appDir ?? '.').trim().replace(/\\/g, '/');
  const dir = raw.replace(/^\.\/+/, '').replace(/\/+$/, '');
  if (dir === '' || dir === '.') return root;
  if (dir.startsWith('/') || /^[a-zA-Z]:/.test(dir) || dir.split('/').includes('..')) {
    throw new Error(`非法的应用目录: ${appDir}`);
  }
  return `${root.replace(/[\\/]+$/, '')}/${dir}`;
}
