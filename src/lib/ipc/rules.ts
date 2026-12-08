//! N5:项目规则来源 IPC —— 对应 Rust 侧 commands::rules。

import { invoke } from '@tauri-apps/api/core';

/** 单个规则来源(路径相对工作区根)。 */
export interface RuleSource {
  path: string;
  /** 内容字符数(裁剪前)。 */
  chars: number;
  /** 因总预算不足未注入。 */
  truncated: boolean;
}

export interface RulesInfo {
  /** 工作区根;未绑定工作区时为 null。 */
  root: string | null;
  /** 浅 → 深排列。 */
  sources: RuleSource[];
  /** 注入总预算(字符)。 */
  budget: number;
}

/** 查询当前会话会注入哪些 AGENTS.md / CLAUDE.md。 */
export const rulesInspect = (sessionId?: string) =>
  invoke<RulesInfo>('rules_inspect', { sessionId: sessionId ?? null });
