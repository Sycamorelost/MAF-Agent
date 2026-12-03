//! M5 开发服务器面板(§8.3):启动 / 停止 / 状态 / 输出尾部 / 健康检查就绪判定。
//!
//! 设计要点:
//! - 就绪判定用 HTTP 健康检查轮询(dev_http_probe),不固定 sleep
//! - 端口冲突显式暴露,并给出候选端口;不静默换端口后仍展示旧地址
//! - 安装依赖是独立授权动作,启动前必须二次确认
//! - 总体状态按「部分可用」聚合:启动了 ≠ 可用,前端通但探测失败也不算通过
//! - 验证步骤(verify:*)不在此列表展示,避免两条链路混在一起

import { useCallback, useEffect, useMemo, useState } from 'react';
import { devHttpProbe } from '../../lib/ipc/devverify';
import {
  devServerList,
  devServerStart,
  devServerStop,
  type DevServerStatus,
} from '../../lib/ipc/devserver';
import { buildProbeUrl, resolveAppCwd, waitForDevServerReady } from '../../lib/devworkbench/devRunner';
import {
  aggregateStatus,
  CANDIDATE_PORTS,
  detectPortConflict,
  isInstallCommand,
  onlyDevServers,
  OVERALL_TEXT,
  suggestPorts,
} from '../../lib/devworkbench/devServerState';
import { useProjectProfileStore } from '../../stores/projectProfile';
import { uiConfirm } from '../confirmService';

interface ProbeState {
  checking: boolean;
  ok: boolean;
  message: string;
}

export function DevServerPanel({ cwd }: { cwd: string | null }) {
  const [servers, setServers] = useState<DevServerStatus[]>([]);
  const [command, setCommand] = useState('');
  const [port, setPort] = useState('');
  const [probes, setProbes] = useState<Record<string, ProbeState>>({});
  const [error, setError] = useState<string | null>(null);
  const [freePorts, setFreePorts] = useState<number[]>([]);
  const [appDir, setAppDir] = useState('.');

  const profile = useProjectProfileStore((s) => (cwd ? s.byRoot[cwd]?.profile ?? null : null));
  const loadProfile = useProjectProfileStore((s) => s.load);

  const refresh = useCallback(async () => {
    try {
      setServers(onlyDevServers(await devServerList(100)));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }, []);

  useEffect(() => {
    void refresh();
    const h = window.setInterval(() => void refresh(), 2000);
    return () => window.clearInterval(h);
  }, [refresh]);

  // 用同一份项目画像预填命令(不重复扫描,也不猜不存在的脚本)
  useEffect(() => {
    void loadProfile(cwd);
  }, [cwd, loadProfile]);

  // 画像变化时保证 appDir 指向真实应用(默认根应用,没有根应用用第一个)
  useEffect(() => {
    if (!profile || profile.apps.length === 0) return;
    if (profile.apps.some((a) => a.dir === appDir)) return;
    setAppDir(profile.apps.find((a) => a.dir === '.')?.dir ?? profile.apps[0].dir);
  }, [profile, appDir]);

  // 切换应用即用该应用的真实脚本预填命令,不猜不存在的脚本
  useEffect(() => {
    const app = profile?.apps.find((a) => a.dir === appDir);
    if (!app) return;
    const cmd = app.scripts.dev ?? app.scripts.start;
    setCommand(cmd ?? '');
    setPort(app.port ? String(app.port) : '');
  }, [appDir, profile]);

  // 多应用时 cwd 必须是所选应用目录;解析失败(..、绝对路径)显式报错
  const appCwd = useMemo(() => {
    if (!cwd) return null;
    try {
      return resolveAppCwd(cwd, appDir);
    } catch {
      return null;
    }
  }, [cwd, appDir]);

  const runProbe = useCallback(async (id: string, portNum: number) => {
    setProbes((prev) => ({ ...prev, [id]: { checking: true, ok: false, message: '健康检查中…' } }));
    const res = await waitForDevServerReady(
      async (url) => {
        try {
          const r = await devHttpProbe(url, 2000);
          return {
            ok: r.ok,
            status: r.status ?? undefined,
            latencyMs: r.latency_ms,
            error: r.error ?? undefined,
          };
        } catch (e) {
          return { ok: false, error: e instanceof Error ? e.message : String(e) };
        }
      },
      buildProbeUrl(portNum),
      { timeoutMs: 30_000, intervalMs: 500 },
    );
    setProbes((prev) => ({
      ...prev,
      [id]: {
        checking: false,
        ok: res.ok,
        message: res.ok
          ? `就绪(${res.attempts} 次探测,${res.elapsedMs}ms)`
          : res.reason ?? '未就绪',
      },
    }));
  }, []);

  const start = useCallback(async () => {
    if (!cwd) {
      setError('尚未打开工作区,无法启动开发服务器');
      return;
    }
    if (!appCwd) {
      setError('应用目录非法(不能是绝对路径或包含 ..),已阻止启动');
      return;
    }
    const trimmed = command.trim();
    if (!trimmed) {
      setError('请输入启动命令,例如 pnpm dev');
      return;
    }
    const portNum = port.trim() ? Number(port.trim()) : null;
    if (portNum !== null && (!Number.isInteger(portNum) || portNum <= 0 || portNum > 65535)) {
      setError('端口必须是 1-65535 的整数');
      return;
    }
    // 安装依赖会改 lockfile / node_modules,和启动服务器不是同一类操作
    if (isInstallCommand(trimmed)) {
      const ok = await uiConfirm({
        title: '确认安装依赖',
        message: `这条命令会安装/更新依赖:\n\n${trimmed}\n\n目录:${appCwd}\n安装会修改 lockfile 与依赖目录。`,
      });
      if (!ok) return;
    }
    setError(null);
    const id = `dev-${Date.now()}`;
    try {
      await devServerStart(id, appCwd, trimmed, portNum ?? null);
      await refresh();
      if (portNum) void runProbe(id, portNum);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }, [cwd, appCwd, command, port, refresh, runProbe]);

  const stop = useCallback(
    async (id: string) => {
      try {
        await devServerStop(id);
        await refresh();
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e));
      }
    },
    [refresh],
  );

  const probeFor = useCallback(
    async (id: string) => {
      const s = servers.find((x) => x.id === id);
      if (!s?.expected_port) {
        setError('该服务器未配置端口,无法探测');
        return;
      }
      await runProbe(id, s.expected_port);
    },
    [servers, runProbe],
  );

  /** 探测候选端口:健康检查失败通常意味着端口空闲(无服务应答)。 */
  const scanFreePorts = useCallback(async (conflictPort: number | null) => {
    const candidates = suggestPorts(conflictPort, [...CANDIDATE_PORTS]);
    const free: number[] = [];
    for (const p of candidates) {
      try {
        const r = await devHttpProbe(buildProbeUrl(p), 1200);
        if (!r.ok) free.push(p);
      } catch {
        free.push(p);
      }
    }
    setFreePorts(free);
  }, []);

  const totalRunning = useMemo(() => servers.filter((s) => s.running).length, [servers]);
  const overall = aggregateStatus(servers, probes);

  return (
    <div className="devserver-panel">
      <div className="devserver-form">
        {profile && profile.apps.length > 1 ? (
          <select
            className="devserver-input"
            data-testid="dev-app-select"
            aria-label="选择应用"
            value={appDir}
            onChange={(e) => setAppDir(e.target.value)}
          >
            {profile.apps.map((a) => (
              <option key={a.dir} value={a.dir}>
                {a.name}({a.dir})
              </option>
            ))}
          </select>
        ) : null}
        <input
          className="devserver-input"
          placeholder="启动命令,例如 pnpm dev"
          value={command}
          onChange={(e) => setCommand(e.target.value)}
        />
        <input
          className="devserver-port"
          placeholder="端口"
          inputMode="numeric"
          value={port}
          onChange={(e) => setPort(e.target.value.replace(/[^0-9]/g, ''))}
        />
        <button type="button" className="btn primary" onClick={() => void start()}>
          启动
        </button>
      </div>
      {cwd ? (
        <div className="devserver-meta">
          启动目录:{appCwd ?? '应用目录非法,已阻止启动'}
        </div>
      ) : null}
      {error ? <div className="devserver-error" role="alert">{error}</div> : null}

      <div className="devserver-summary">
        <span className={`dwb-chip ${overall === 'ok' ? 'ok' : overall === 'partial' ? 'warn' : ''}`}>
          {OVERALL_TEXT[overall]}
        </span>
        共 {servers.length} 个,运行中 {totalRunning} 个
      </div>

      <ul className="devserver-list">
        {servers.map((s) => {
          const probe = probes[s.id];
          const conflict = detectPortConflict(s.tail);
          const candidates = conflict.conflict ? suggestPorts(conflict.port, freePorts) : [];
          return (
            <li key={s.id} className={`devserver-item${s.running ? ' running' : ''}`}>
              <div className="devserver-item-head">
                <span className="devserver-cmd" title={s.command}>{s.command}</span>
                <span className={`devserver-state${s.running ? ' on' : ' off'}`}>
                  {s.running ? '运行中' : `已退出(${s.exit_code ?? '?'})`}
                </span>
                <span className="devserver-actions">
                  <button type="button" className="btn xs" onClick={() => void probeFor(s.id)}>
                    探测
                  </button>
                  <button type="button" className="btn xs danger" onClick={() => void stop(s.id)}>
                    停止
                  </button>
                </span>
              </div>
              <div className="devserver-meta">
                pid {s.pid ?? '-'}
                {s.expected_port ? ` · 端口 ${s.expected_port}` : ''}
                {probe ? (
                  <span className={`devserver-probe ${probe.checking ? 'checking' : probe.ok ? 'ok' : 'fail'}`}>
                    {probe.message}
                  </span>
                ) : null}
              </div>

              {conflict.conflict ? (
                <div className="devserver-conflict">
                  端口{conflict.port ? ` ${conflict.port} ` : ''}被占用,该服务未就绪。
                  {candidates.length > 0 ? ` 可试端口:${candidates.join(' / ')}` : ''}
                  <span className="sp" />
                  <button
                    type="button"
                    className="btn xs"
                    onClick={() => void scanFreePorts(conflict.port)}
                  >
                    探测空闲端口
                  </button>
                </div>
              ) : null}
              {conflict.conflict && freePorts.length > 0 ? (
                <div className="devserver-meta">
                  实测空闲:
                  {freePorts.map((p) => (
                    <button key={p} type="button" className="btn xs" onClick={() => setPort(String(p))}>
                      {p}
                    </button>
                  ))}
                  <span>(选定端口后改命令重试,不要沿用旧地址)</span>
                </div>
              ) : null}

              {s.tail.length > 0 ? (
                <pre className="devserver-tail">{s.tail.slice(-30).join('\n')}</pre>
              ) : null}
            </li>
          );
        })}
        {servers.length === 0 ? <li className="devserver-empty">暂无开发服务器</li> : null}
      </ul>
    </div>
  );
}
