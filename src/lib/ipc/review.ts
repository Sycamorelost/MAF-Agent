//! N4/P7:评审与诊断 IPC —— 对应 Rust 侧 commands::review。

import { invoke } from '@tauri-apps/api/core';

export interface ChangedFile {
  path: string;
  size: number;
  binary: boolean;
}

export interface ReviewRisk {
  /** 稳定规则 ID(如 conflict_marker / no_test_run) */
  rule_id: string;
  /** static / structural / evidence */
  layer: string;
  /** high / medium / low */
  level: string;
  file: string;
  line: number | null;
  reason: string;
  suggestion: string;
  /** 未处理前不得把本轮结论标为「可交付」 */
  blocking: boolean;
}

/** 按层聚合后的风险视图(层顺序由后端固定)。 */
export interface ReviewLayer {
  id: string;
  label: string;
  count: number;
  risks: ReviewRisk[];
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
  /** 扁平风险列表(按严重度排序,兼容旧调用) */
  risks: ReviewRisk[];
  /** 分层风险(只含非空层) */
  layers: ReviewLayer[];
  /** 阻断项数量 */
  blocking: number;
  evidence: ReviewEvidence[];
  unverified: string[];
}

/** 聚合本轮变更 / 分层风险 / 证据。 */
export const reviewSummary = (sessionId: string) =>
  invoke<ReviewData>('review_summary', { sessionId });

/** 导出 OTLP 兼容 JSON 到工作区 outputs/traces/,返回相对路径。 */
export const reviewExport = (sessionId: string) =>
  invoke<string>('review_export', { sessionId });
