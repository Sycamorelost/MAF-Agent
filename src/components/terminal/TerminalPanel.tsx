//! 终端面板 —— 用户 PTY 终端的创建、切换、停止与展示。
//!
//! 安全(§7.1):本面板是 terminal_* IPC 的唯一调用方。
//!
//! 生命周期(用户可见行为):
//! - 终端由后端 PTY 持有,面板卸载/切页签/切项目都不销毁它
//! - 重挂时先从 `terminal_list` 认领仍存活的终端,再从 `terminal_replay` 恢复屏幕
//! - 只有用户点「停止」或退出应用才真正结束进程

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import {
  terminalCreate,
  terminalList,
  terminalListShells,
  terminalStop,
  type ShellProfile,
} from '../../lib/ipc/terminal';
import type { SessionTrace } from '../../lib/toolTrace';
import { IconPlus, IconStop } from '../icons';
import { TerminalView } from './TerminalView';
import { AgentTaskView, hasAgentCommands } from './AgentTaskView';
import { useTerminalsStore, workspaceKey } from '../../stores/terminals';

export interface TerminalPanelProps {
  /** 终端初始 cwd(通常为当前工作区) */
  cwd?: string | null;
  sessionId?: string | null;
  /** 面板当前是否可见。不可见时不抢焦点,重新可见时再抢回来 */
  visible?: boolean;
  /** Agent 命令轨迹:以只读标签展示,与用户 PTY 权限分离(§7.1) */
  agentTraces?: SessionTrace[];
}

export function TerminalPanel({ cwd, sessionId, visible = true, agentTraces }: TerminalPanelProps) {
  const key = workspaceKey(sessionId, cwd);
  const ws = useTerminalsStore((s) => s.byKey[key]);
  const tabs = ws?.tabs ?? [];
  const activeId = ws?.activeId ?? null;
  const hasAgent = useMemo(() => hasAgentCommands(agentTraces ?? []), [agentTraces]);
  // Agent 只读标签没有 PTY,单独用本地态表示「当前看的是它」
  const [showAgent, setShowAgent] = useState(false);
  const agentVisible = showAgent || (tabs.length === 0 && hasAgent);

  const [shells, setShells] = useState<ShellProfile[]>([]);
  const [probeFailed, setProbeFailed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  // 点终端标签本身会把焦点抢到 <button> 上(键盘输入进不去)。
  // 递增这个计数让 TerminalView 再抢一次焦点。
  const [focusTick, setFocusTick] = useState(0);
  const mounted = useRef(true);
  const bootstrapped = useRef<string>('');
  // 用户在创建过程中就点了停止:创建完成后要立刻把这个 PTY 关掉,
  // 否则会残留一个"用户以为已经关了"的终端(实测可复现)。
  const pendingCancel = useRef(false);
  // 有没有创建在路上。用 ref 而不是渲染值,避免闭包读到过期状态。
  const inflight = useRef(0);

  useEffect(() => {
    mounted.current = true;
    void terminalListShells()
      .then((list) => {
        if (!mounted.current) return;
        setShells(list);
        setProbeFailed(false);
      })
      .catch(() => {
        // 探测失败不等于"有 PowerShell":不伪造可用入口,由用户确认环境后重挂
        if (!mounted.current) return;
        setShells([]);
        setProbeFailed(true);
      });
    return () => {
      mounted.current = false;
    };
  }, []);

  const createTerminal = useCallback(
    async (shell?: string) => {
      // 用 inflight 而不是渲染值 busy 做闸门:手抖双击时两次 click 拿到的是
      // 同一份闭包(busy 都还是 false),只靠 state 会建出两个 PTY。
      if (inflight.current > 0) return;
      // 每轮创建都从干净的取消标记开始,避免上一轮的标记误杀新终端
      pendingCancel.current = false;
      inflight.current += 1;
      setBusy(true);
      setErr(null);
      try {
        const chosen = shell ?? shells.find((s) => s.available)?.path ?? 'powershell.exe';
        const res = await terminalCreate({
          shell: chosen,
          cwd: cwd ?? undefined,
          session_id: sessionId ?? undefined,
          cols: 120,
          rows: 30,
        });
        if (!mounted.current) return;
        // 创建期间用户已经点了停止 → 立即回收,不登记标签
        if (pendingCancel.current) {
          pendingCancel.current = false;
          await terminalStop(res.terminal_id).catch(() => undefined);
          return;
        }
        useTerminalsStore.getState().addTab(key, res.terminal_id);
      } catch (e) {
        setErr(e instanceof Error ? e.message : String(e));
        // 失败也要落 initialized,否则重挂会再次自动建终端(旧版无守卫会无限重试)
        useTerminalsStore.getState().markInitialized(key);
      } finally {
        inflight.current = Math.max(0, inflight.current - 1);
        setBusy(false);
      }
    },
    [shells, cwd, sessionId, key],
  );

  // 挂载/切回项目:认领后端仍存活的终端。
  // 刻意**不**在没有终端时自动新建:自动创建会让"清空后再挂载"凭空冒出一个终端,
  // 与用户的停止操作混在一起,是之前"点了停止却残留"的主要来源。
  useEffect(() => {
    if (bootstrapped.current === key) return;
    bootstrapped.current = key;
    let cancelled = false;
    void (async () => {
      try {
        const live = await terminalList();
        if (cancelled || !mounted.current) return;
        const mine = live
          .filter((t) => (sessionId ? t.session_id === sessionId : true))
          .map((t) => ({ id: t.id, shell: t.shell, exit_code: t.exit_code }));
        useTerminalsStore.getState().adopt(key, mine);
      } catch {
        // 列表不可用(例如非 Tauri 环境):保持空态,由用户显式点 + 新建
        useTerminalsStore.getState().markInitialized(key);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [key, sessionId]);

  const stopTerminal = useCallback(
    async (id: string) => {
      try {
        await terminalStop(id);
      } catch {
        /* 已退出则忽略 */
      }
      useTerminalsStore.getState().removeTab(key, id);
    },
    [key],
  );

  const onExit = useCallback(
    (id: string, code: number | null) => {
      useTerminalsStore.getState().markExited(key, id, code);
    },
    [key],
  );

  return (
    <div className="term-panel">
      <div className="term-tabs" role="tablist">
        {hasAgent && (
          <button
            type="button"
            role="tab"
            aria-selected={agentVisible}
            className={`term-tab term-tab-ro${agentVisible ? ' active' : ''}`}
            onClick={() => setShowAgent(true)}
            title="Agent 命令记录(只读,不能输入)"
          >
            Agent 任务
          </button>
        )}
        {tabs.map((t) => (
          <button
            key={t.id}
            type="button"
            role="tab"
            aria-selected={!agentVisible && activeId === t.id}
            className={`term-tab${!agentVisible && activeId === t.id ? ' active' : ''}${t.exited ? ' exited' : ''}`}
            onClick={() => {
              setShowAgent(false);
              useTerminalsStore.getState().setActive(key, t.id);
              setFocusTick((n) => n + 1);
            }}
            title={t.id}
          >
            {t.label}
          </button>
        ))}
        <span className="sp" />
        <button
          type="button"
          className="icon-btn"
          title={probeFailed ? '未探测到可用 shell' : '新建终端'}
          disabled={busy || probeFailed}
          onClick={() => {
            setShowAgent(false);
            void createTerminal();
          }}
        >
          <IconPlus size={13} />
        </button>
        <button
          type="button"
          className="icon-btn"
          title="停止当前终端"
          disabled={agentVisible}
          onClick={() => {
            // 不能读渲染闭包里的 activeId:addTab 之后到组件重渲染之间它还可能是旧值,
            // 那个窗口里点击会被"看起来可用但什么都不做"地吞掉,留下残留终端。
            pendingCancel.current = inflight.current > 0;
            const live = useTerminalsStore.getState().byKey[key]?.activeId ?? null;
            if (live) void stopTerminal(live);
          }}
        >
          <IconStop size={13} />
        </button>
      </div>

      {err && <div className="term-err">{err}</div>}

      <div className="term-body">
        {agentVisible && <AgentTaskView traces={agentTraces ?? []} />}
        {!agentVisible && tabs.length === 0 && !busy && (
          <div className="term-empty">
            {probeFailed
              ? '未探测到可用终端 shell(请安装 PowerShell 或 Git Bash 后重新打开面板)。'
              : '还没有终端。点击 + 新建一个。'}
          </div>
        )}
        {tabs.map((t) => (
          <div
            key={t.id}
            className="term-pane"
            style={{ display: !agentVisible && activeId === t.id ? 'block' : 'none' }}
          >
            <TerminalView
              terminalId={t.id}
              active={visible && !agentVisible && activeId === t.id}
              focusTick={focusTick}
              onExit={(code) => onExit(t.id, code)}
            />
          </div>
        ))}
      </div>

      {shells.length > 1 && (
        <div className="term-shellbar">
          {shells.map((s) => (
            <button
              key={s.path}
              type="button"
              className="term-shell-btn"
              disabled={busy}
              onClick={() => void createTerminal(s.path)}
              title={`新建 ${s.kind} 终端`}
            >
              + {s.kind}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
