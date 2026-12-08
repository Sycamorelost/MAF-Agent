//! N4:评审与诊断 IPC —— 对应 Rust 侧 commands::review。

import { invoke } from '@tauri-apps/api/core';

export interface ChangedFile {
  path: string;
  size: number;
  binary: boolean;
}

export interface ReviewRisk {
  /** high / medium / low */
  level: string;
  file: string;
  line: number | null;
  reason: string;
  suggestion: string;
}

export interface ReviewEvidence {
  command: string;
  exit_code: number | null;
  excerpt: string;
  created: string;
}

export interface ReviewData {
  session_id: string;
  checkpoint_id: string | null;
  created: string | null;
  changed: ChangedFile[];
  risks: ReviewRisk[];
  evidence: ReviewEvidence[];
  unverified: string[];
}

/** 聚合本轮变更 / 风险 / 证据。 */
export const reviewSummary = (sessionId: string) =>
  invoke<ReviewData>('review_summary', { sessionId });

/** 导出 OTLP 兼容 JSON 到工作区 outputs/traces/,返回相对路径。 */
export const reviewExport = (sessionId: string) =>
  invoke<string>('review_export', { sessionId });
