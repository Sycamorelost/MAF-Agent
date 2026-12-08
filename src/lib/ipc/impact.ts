//! N3:影响面分析 IPC —— 对应 Rust 侧 commands::impact。

import { invoke } from '@tauri-apps/api/core';

export interface ImpactDependent {
  path: string;
  /** 它依赖了哪些变更文件 */
  via: string[];
}

export interface Impact {
  changed: string[];
  dependents: ImpactDependent[];
  /** 建议运行的测试文件 */
  tests: string[];
  /** high: 全部解析成功;medium: 有变更文件未纳入扫描;low: 扫描截断 */
  confidence: 'high' | 'medium' | 'low';
  scanned: number;
}

/** 分析变更文件的一跳影响面。 */
export const impactAnalyze = (paths: string[], sessionId?: string) =>
  invoke<Impact>('impact_analyze', { paths, sessionId: sessionId ?? null });
