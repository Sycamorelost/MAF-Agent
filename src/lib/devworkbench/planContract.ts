//! C1 计划契约化:把任务的「验收标准」变成可执行检查。
//!
//! 只在批准前做纯文本归类,不猜命令:
//! - 验收里出现可识别的运行命令(反引号或裸命令) → 可执行命令检查
//! - 只出现文件路径 → 文件检查(由变更集/工作区核对)
//! - 两者都没有 → 人工确认(必须显式显示,不能伪装成已覆盖)
//!
//! 批准后 `contractVerifySpecs` 把命令检查并入验证卡的步骤,验收标准才真正"跑"起来。

import type { DevPlan, DevTask } from './types';
import type { VerifyStepSpec } from './verifySteps';

export type ContractCheckKind = 'command' | 'file' | 'manual';

export interface ContractCheck {
  taskId: string;
  /** 原始验收标准 */
  acceptance: string;
  kind: ContractCheckKind;
  /** 可执行命令;非 command 检查为 null */
  command: string | null;
  /** 关联文件(任务声明文件 + 验收里出现的路径) */
  files: string[];
  /** 为什么只能人工确认 */
  reason: string | null;
}

export interface PlanContract {
  checks: ContractCheck[];
  /** 可执行检查数(command + file) */
  executable: number;
  /** 只能人工确认的数量 */
  manual: number;
  /** 覆盖率 0..1 */
  coverage: number;
}

const RUNNER_RE = /^(?:corepack\s+)?(?:npm|pnpm|yarn|bun|cargo|go|python|pytest|node|npx|make|deno)\b/i;
const FILE_RE = /([\w./\\-]+\.(?:tsx?|jsx?|mjs|cjs|css|scss|rs|json|md|html|py|go|java|kt|sql|sh|yml|yaml))\b/gi;
const BACKTICK_RE = /`([^`\n]+)`/g;

/** 规范化命令:去掉 corepack 前缀与多余空白,用于跨卡去重。 */
export function normalizeCommand(cmd: string): string {
  return cmd
    .replace(/^corepack\s+/i, '')
    .replace(/\s+/g, ' ')
    .trim();
}

function commandsIn(text: string): string[] {
  const found: string[] = [];
  for (const m of text.matchAll(BACKTICK_RE)) {
    const v = m[1].trim();
    if (RUNNER_RE.test(v)) found.push(v);
  }
  // 没有反引号时退化为裸命令匹配(只取已知运行器开头的片段)
  if (found.length === 0) {
    const bare = text.match(
      /(?:^|[\s:：])((?:corepack\s+)?(?:npm|pnpm|yarn|bun|cargo|go|pytest|npx)\s+[^\s,，。;；]+(?:\s+[^\s,，。;；]+){0,3})/i,
    );
    if (bare) found.push(bare[1].trim());
  }
  return found;
}

function filesIn(text: string): string[] {
  const out = new Set<string>();
  for (const m of text.matchAll(FILE_RE)) out.add(m[1].replace(/\\/g, '/'));
  return [...out];
}

function classify(task: DevTask, acceptance: string): ContractCheck {
  const fileHits = filesIn(acceptance);
  const cmdHits = commandsIn(acceptance);
  const files = [...new Set([...task.files, ...fileHits])];
  if (cmdHits.length > 0) {
    return { taskId: task.id, acceptance, kind: 'command', command: cmdHits[0], files, reason: null };
  }
  if (fileHits.length > 0) {
    return {
      taskId: task.id,
      acceptance,
      kind: 'file',
      command: null,
      files,
      reason: null,
    };
  }
  return {
    taskId: task.id,
    acceptance,
    kind: 'manual',
    command: null,
    files,
    reason: '未包含命令或文件路径,需人工确认',
  };
}

/** 由计划生成契约:每个任务逐条验收标准归类。 */
export function buildPlanContract(plan: DevPlan): PlanContract {
  const checks: ContractCheck[] = [];
  for (const task of plan.tasks) {
    for (const acceptance of task.acceptance) checks.push(classify(task, acceptance));
  }
  const executable = checks.filter((c) => c.kind !== 'manual').length;
  return {
    checks,
    executable,
    manual: checks.length - executable,
    coverage: checks.length === 0 ? 0 : executable / checks.length,
  };
}

/** 批准后并入验证卡:只把命令检查变成可运行步骤,文件检查不伪造命令。 */
export function contractVerifySpecs(contract: PlanContract | null): VerifyStepSpec[] {
  if (!contract) return [];
  return contract.checks
    .filter((c) => c.kind === 'command' && c.command)
    .map((c, i) => ({
      key: `contract-${c.taskId}-${i}`,
      label: `契约:${c.acceptance.length > 24 ? `${c.acceptance.slice(0, 24)}…` : c.acceptance}`,
      command: c.command,
      cwd: null,
      recommended: true,
    }));
}
