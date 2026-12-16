//! N3/P7:影响面分析 IPC —— 对应 Rust 侧 commands::impact。

import { invoke } from '@tauri-apps/api/core';

export interface ImpactDependent {
  path: string;
  /** 它依赖了哪些「上一跳」文件 */
  via: string[];
  /** 1 = 直接依赖变更文件;2+ = 间接 */
  depth: number;
}

export interface Impact {
  changed: string[];
  dependents: ImpactDependent[];
  /** 建议运行的测试文件(变更文件自身测试优先,其次按跳数) */
  tests: string[];
  /** high: 全部解析成功;medium: 有变更文件未纳入扫描;low: 扫描截断 */
  confidence: 'high' | 'medium' | 'low';
  scanned: number;
  /** 未纳入扫描的变更文件(不存在 / 在忽略目录 / 超出上限) */
  unresolved: string[];
  /** 实际使用的最大跳数 */
  max_depth: number;
}

/**
 * 分析变更文件的影响面。
 * `depth` 为可选跳数(1~3,默认 2):1 只看直接依赖,2 追加一跳间接。
 */
export const impactAnalyze = (paths: string[], sessionId?: string, depth?: number) =>
  invoke<Impact>('impact_analyze', {
    paths,
    sessionId: sessionId ?? null,
    depth: depth ?? null,
  });
