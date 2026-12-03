//! M5 开发服务器状态判定(§8.3)—— 纯函数,便于测试。
//!
//! 三条硬规则:
//! - 安装依赖属于独立授权动作,不能和"启动开发服务器"混在一个点击里
//! - 端口冲突要显式暴露并给候选端口,不静默换端口后仍展示旧地址
//! - 前端可打开但后端失败 → 总体状态必须是「部分可用」

import { VERIFY_ID_PREFIX } from './verifyRunner';
import type { DevServerStatus } from '../ipc/devserver';

/** 候选端口:常见开发服务器默认端口,按顺序探测 */
export const CANDIDATE_PORTS = [3000, 3001, 5000, 5173, 8000, 8080] as const;

const INSTALL_RE =
  /(^|\s)(npm|pnpm|yarn|bun)\s+(i|install|add|ci)\b|pip3?\s+install\b|uv\s+(pip\s+)?install\b|cargo\s+(add|install)\b/i;

/** 是否安装/新增依赖的命令(需要单独确认)。 */
export function isInstallCommand(command: string): boolean {
  return INSTALL_RE.test(command);
}

const PORT_CONFLICT_RE = /EADDRINUSE|address already in use|port \d+ is already in use/i;
const PORT_NUM_RE = /(?::(\d{2,5})\b|port\s+(\d{2,5}))/i;

export interface PortConflict {
  conflict: boolean;
  /** 输出里能识别出的端口(null = 只知道冲突,不知道是哪个端口) */
  port: number | null;
}

/** 从输出尾部识别端口冲突。 */
export function detectPortConflict(tail: string[]): PortConflict {
  const text = tail.join('\n');
  if (!PORT_CONFLICT_RE.test(text)) return { conflict: false, port: null };
  const m = PORT_NUM_RE.exec(text);
  const raw = m ? Number(m[1] ?? m[2]) : NaN;
  return { conflict: true, port: Number.isInteger(raw) ? raw : null };
}

/** 过滤掉验证步骤留下的临时记录(它们不是开发服务器)。 */
export function onlyDevServers(servers: DevServerStatus[]): DevServerStatus[] {
  return servers.filter((s) => !s.id.startsWith(VERIFY_ID_PREFIX));
}

export type OverallState = 'none' | 'ok' | 'partial' | 'down';

export interface ProbeLike {
  checking: boolean;
  ok: boolean;
}

/**
 * 总体状态:
 * - 没有任何服务器 → none
 * - 有服务器退出 → partial(还有别的在跑)或 down(全部退出)
 * - 全部在跑但探测未通过 → partial(启动了 ≠ 可用)
 */
export function aggregateStatus(
  servers: DevServerStatus[],
  probes: Record<string, ProbeLike | undefined>,
): OverallState {
  if (servers.length === 0) return 'none';
  const running = servers.filter((s) => s.running);
  if (running.length === 0) return 'down';
  const badProbe = running.some((s) => {
    const p = probes[s.id];
    return p && !p.checking && !p.ok;
  });
  if (badProbe || running.length !== servers.length) return 'partial';
  return 'ok';
}

export const OVERALL_TEXT: Record<OverallState, string> = {
  none: '无服务',
  ok: '可用',
  partial: '部分可用',
  down: '全部退出',
};

/** 给冲突端口挑候选:排除被占用端口本身。 */
export function suggestPorts(conflictPort: number | null, free: number[] = []): number[] {
  const pool = free.length > 0 ? free : [...CANDIDATE_PORTS];
  return pool.filter((p) => p !== conflictPort).slice(0, 3);
}
