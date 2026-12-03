//! M5 验证执行器(§8.4)—— 复用开发服务器监管器跑一次性命令。
//!
//! 为什么复用 dev_server_*:它已经是「在 cwd 里跑一条命令行、收集有界输出、可停止」
//! 的完整实现;验证步骤需要的正是这些能力。**不新增 Rust 命令**,避免第二套进程管理。
//!
//! 与开发服务器的区别只在外围:验证有超时、跑完即停、id 带 `verify:` 前缀
//! (运行页据此把它从「开发服务器」列表中过滤掉),结果转成 VerifyStep/FailureDigest。

import { devServerStart, devServerStatus, devServerStop } from '../ipc/devserver';
import { sleep } from './timer';
import type { FailureDigest, VerifyStep } from './verifyReport';

/** 验证记录 id 前缀:运行页过滤用,避免验证命令混进服务器列表。 */
export const VERIFY_ID_PREFIX = 'verify:';
export const DEFAULT_VERIFY_TIMEOUT_MS = 300_000;

export interface VerifyRunResult {
  status: 'passed' | 'failed';
  exitCode: number | null;
  timedOut: boolean;
  durationMs: number;
  /** 输出尾部(有界) */
  tail: string[];
}

export interface RunVerifyOptions {
  /** 步骤 key,用于构造唯一 id 与报告 */
  key: string;
  cwd: string;
  command: string;
  timeoutMs?: number;
  intervalMs?: number;
  /** 注入便于测试:默认用真实 IPC */
  start?: typeof devServerStart;
  status?: typeof devServerStatus;
  stop?: typeof devServerStop;
  now?: () => number;
}

/**
 * 跑一个验证命令。
 * - 进程退出码 0 → passed;非 0 → failed
 * - 超过 timeout → 停止进程并记 failed(timedOut=true),不把「还在跑」当成功
 * - 启动失败(命令不存在等)→ failed,退出码为 null
 */
export async function runVerifyCommand(opts: RunVerifyOptions): Promise<VerifyRunResult> {
  const {
    key,
    cwd,
    command,
    timeoutMs = DEFAULT_VERIFY_TIMEOUT_MS,
    intervalMs = 200,
    start = devServerStart,
    status = devServerStatus,
    stop = devServerStop,
    now = Date.now,
  } = opts;

  const id = `${VERIFY_ID_PREFIX}${key}:${now()}`;
  const startedAt = now();
  try {
    await start(id, cwd, command, null);
  } catch (e) {
    return {
      status: 'failed',
      exitCode: null,
      timedOut: false,
      durationMs: now() - startedAt,
      tail: [e instanceof Error ? e.message : String(e)],
    };
  }

  let timedOut = false;
  let exitCode: number | null = null;
  let tail: string[] = [];
  for (;;) {
    if (now() - startedAt > timeoutMs) {
      timedOut = true;
      break;
    }
    await sleep(intervalMs);
    try {
      const s = await status(id, 120);
      tail = s.tail;
      if (!s.running) {
        exitCode = s.exit_code;
        break;
      }
    } catch {
      // 记录已被监管器回收(很少见):按失败处理,不静默当通过
      break;
    }
  }

  // 无论正常退出还是超时,都从监管器里移除,避免残留条目
  try {
    await stop(id);
  } catch {
    /* 已退出时 stop 不报错也不影响结论 */
  }

  return {
    status: !timedOut && exitCode === 0 ? 'passed' : 'failed',
    exitCode,
    timedOut,
    durationMs: now() - startedAt,
    tail,
  };
}

/** 把失败的输出尾部转成有界 FailureDigest(只回灌相关片段)。 */
export function toFailureDigest(
  command: string,
  result: VerifyRunResult,
  attempts = 1,
): FailureDigest {
  const lines = result.tail.filter((l) => l.trim().length > 0);
  const excerpt = lines.slice(-12).join('\n').slice(0, 2000);
  return {
    command,
    exit_code: result.exitCode,
    excerpt: result.timedOut
      ? `超时未结束(${Math.round(result.durationMs / 1000)}s)\n${excerpt}`
      : excerpt || '(无输出)',
    attempts,
  };
}

/** 把一次执行结果转成 VerifyStep(executed 恒为 true:这里只处理真的跑过的步骤)。 */
export function toVerifyStep(
  spec: { key: string; label: string },
  result: VerifyRunResult,
): VerifyStep {
  return {
    key: spec.key,
    label: spec.label,
    status: result.status === 'passed' ? 'passed' : 'failed',
    executed: true,
    duration_ms: result.durationMs,
    detail: result.status === 'failed' ? toFailureDigest(spec.key, result).excerpt.slice(0, 300) : undefined,
  };
}
