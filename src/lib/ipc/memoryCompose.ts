//! 记忆注入的 IPC 契约(从 memory.ts 拆出,保持单文件 ≤400 行)。
//!
//! 注入结果由后端 `memory::compose` 唯一实现,前端只做展示与发送前取值。

import { invoke } from '@tauri-apps/api/core';
import type { MemoryScope } from './memory';

export interface ComposeLayer {
  scope: MemoryScope;
  tokens: number;
  budget: number;
  count: number;
  dropped: number;
}

export interface ComposeDropped {
  id: number;
  scope: string;
  kind: string;
  title: string;
  /** strategy = 当前策略不注入;budget = 预算不足被裁 */
  reason?: 'strategy' | 'budget';
  tokens?: number;
}

export interface ComposeResult {
  text: string;
  tokens: number;
  budget: number;
  layers: ComposeLayer[];
  dropped: ComposeDropped[];
  project_id: string | null;
}

/** 三层注入(后端唯一实现):发送前与记忆中心注入预览共用。 */
export const memoryCompose = (sessionId: string, strategy?: string) =>
  invoke<ComposeResult>('memory_compose', {
    sessionId,
    strategy: strategy ?? null,
  });
