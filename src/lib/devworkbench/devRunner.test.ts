import { describe, expect, it, vi } from 'vitest';
import {
  buildProbeUrl,
  pickDevApp,
  pickDevScript,
  resolveAppCwd,
  waitForDevServerReady,
  type ProbeResult,
} from './devRunner';
import type { ProjectProfile } from './types';

const makeApp = (overrides: Partial<ProjectProfile['apps'][number]> = {}): ProjectProfile['apps'][number] => ({
  dir: '.',
  name: 'app',
  manager: 'pnpm',
  scripts: {},
  frameworks: [],
  port: null,
  ...overrides,
});

const makeProfile = (overrides: Partial<ProjectProfile> = {}): ProjectProfile => ({
  root: '/repo',
  package_manager: 'pnpm',
  lockfile: 'pnpm-lock.yaml',
  is_monorepo: false,
  apps: [],
  missing: [],
  has_agents_md: false,
  has_claude_md: false,
  has_skills_dir: false,
  env_keys: [],
  env_sample: null,
  generated_at_ms: 0,
  cache_key: 'k',
  ...overrides,
});

describe('pickDevScript', () => {
  it('优先返回根应用的 dev 脚本', () => {
    const p = makeProfile({
      apps: [
        makeApp({ dir: 'web', scripts: { dev: 'vite' }, port: 5173 }),
        makeApp({ dir: '.', scripts: { dev: 'vite --root .', start: 'serve' }, port: 3000 }),
      ],
    });
    expect(pickDevScript(p)).toEqual({ command: 'vite --root .', port: 3000, appDir: '.' });
  });

  it('没有 dev 时回退到 start', () => {
    const p = makeProfile({
      apps: [makeApp({ dir: '.', scripts: { start: 'next start' }, port: 3000 })],
    });
    expect(pickDevScript(p).command).toBe('next start');
  });

  it('没有任何应用时返回 null', () => {
    const p = makeProfile();
    expect(pickDevScript(p)).toEqual({ command: null, port: null, appDir: '.' });
  });

  it('没有根应用时用第一个应用', () => {
    const p = makeProfile({
      apps: [makeApp({ dir: 'packages/app', scripts: { dev: 'vite' }, port: 5173 })],
    });
    expect(pickDevScript(p).appDir).toBe('packages/app');
  });
});

describe('resolveAppCwd', () => {
  it('根应用返回工作区根', () => {
    expect(resolveAppCwd('D:/repo', '.')).toBe('D:/repo');
    expect(resolveAppCwd('D:/repo', '')).toBe('D:/repo');
    expect(resolveAppCwd('D:/repo/', './')).toBe('D:/repo/');
  });

  it('子应用拼到根下并统一分隔符', () => {
    expect(resolveAppCwd('D:/repo', 'packages/web')).toBe('D:/repo/packages/web');
    expect(resolveAppCwd('D:/repo', 'packages\\web\\')).toBe('D:/repo/packages/web');
  });

  it('拒绝绝对路径与 .. 逃逸', () => {
    expect(() => resolveAppCwd('D:/repo', '../evil')).toThrow('非法');
    expect(() => resolveAppCwd('D:/repo', 'packages/../../evil')).toThrow('非法');
    expect(() => resolveAppCwd('D:/repo', 'C:/Windows')).toThrow('非法');
    expect(() => resolveAppCwd('D:/repo', '/etc')).toThrow('非法');
  });
});

describe('pickDevApp', () => {
  it('根应用优先', () => {
    const p = makeProfile({
      apps: [
        makeApp({ dir: 'web', scripts: { dev: 'vite' }, port: 5173 }),
        makeApp({ dir: '.', scripts: { dev: 'next dev' }, port: 3000 }),
      ],
    });
    const picked = pickDevApp(p);
    expect(picked.appDir).toBe('.');
    expect(picked.command).toBe('next dev');
    expect(picked.port).toBe(3000);
  });

  it('没有应用时返回 null 而不是编造命令', () => {
    const picked = pickDevApp(makeProfile());
    expect(picked.app).toBeNull();
    expect(picked.command).toBeNull();
    expect(picked.appDir).toBe('.');
  });
});

describe('buildProbeUrl', () => {
  it('使用 127.0.0.1 回环地址', () => {
    expect(buildProbeUrl(5173)).toBe('http://127.0.0.1:5173/');
    expect(buildProbeUrl(3000, '/health')).toBe('http://127.0.0.1:3000/health');
    expect(buildProbeUrl(3000, 'health')).toBe('http://127.0.0.1:3000/health');
  });
});

describe('waitForDevServerReady', () => {
  // 可控定时器:不真实等待。flush 异步以让出微任务,让 await 续体有机会执行。
  const mkTimer = () => {
    const q: Array<() => void> = [];
    return {
      timer: { set: (fn: () => void) => q.push(fn), clear: () => {} },
      flush: async (rounds = 100) => {
        for (let i = 0; i < rounds; i++) {
          while (q.length) q.shift()!();
          await Promise.resolve();
        }
      },
    };
  };

  it('首次探测即成功时只调用一次,不固定 sleep', async () => {
    let calls = 0;
    const probe = () => {
      calls += 1;
      return Promise.resolve({ ok: true, status: 200, latencyMs: 12 } satisfies ProbeResult);
    };
    const { timer, flush } = mkTimer();
    const p = waitForDevServerReady(probe, 'http://127.0.0.1:1', { timer });
    await flush();
    const res = await p;
    expect(res.ok).toBe(true);
    expect(calls).toBe(1);
    expect(res.attempts).toBe(1);
  });

  it('前两次失败第三次成功,按退避轮询', async () => {
    let calls = 0;
    const probe = () => {
      calls += 1;
      return Promise.resolve(
        calls >= 3 ? { ok: true } : { ok: false, error: 'conn refused' },
      );
    };
    const { timer, flush } = mkTimer();
    const p = waitForDevServerReady(probe, 'u', { timer, intervalMs: 1 });
    await flush(10);
    const res = await p;
    expect(res.ok).toBe(true);
    expect(res.attempts).toBe(3);
  });

  it('超时仍失败时返回 ok:false 与原因', async () => {
    const probe = () => Promise.resolve({ ok: false, error: 'e' });
    const { timer, flush } = mkTimer();
    const p = waitForDevServerReady(probe, 'u', {
      timer,
      timeoutMs: 100,
      intervalMs: 1,
      maxAttempts: 10,
    });
    await flush(30);
    const res = await p;
    expect(res.ok).toBe(false);
    expect(res.reason).toContain('健康检查失败');
    expect(res.attempts).toBeGreaterThan(1);
  });

  it('达到 maxAttempts 上限即停止', async () => {
    let calls = 0;
    const probe = () => {
      calls += 1;
      return Promise.resolve({ ok: false });
    };
    const { timer, flush } = mkTimer();
    const p = waitForDevServerReady(probe, 'u', {
      timer,
      timeoutMs: 1_000_000,
      intervalMs: 1,
      maxAttempts: 3,
    });
    await flush(20);
    const res = await p;
    expect(res.ok).toBe(false);
    expect(calls).toBe(3);
    expect(res.attempts).toBe(3);
  });

  it('探测抛异常被捕获为失败,不中断轮询', async () => {
    let calls = 0;
    const probe = () => {
      calls += 1;
      if (calls < 2) return Promise.reject(new Error('boom'));
      return Promise.resolve({ ok: true });
    };
    const { timer, flush } = mkTimer();
    const p = waitForDevServerReady(probe, 'u', { timer });
    await flush(10);
    const res = await p;
    expect(res.ok).toBe(true);
  });

  it('不使用固定 sleep 后声称成功:成功必须有成功探测', async () => {
    const probe = vi.fn(() => Promise.resolve({ ok: false }));
    const { timer, flush } = mkTimer();
    const p = waitForDevServerReady(probe, 'u', {
      timer,
      timeoutMs: 50,
      intervalMs: 1,
      maxAttempts: 5,
    });
    await flush(100);
    const res = await p;
    expect(res.ok).toBe(false);
    expect(probe).toHaveBeenCalled();
  });
});
