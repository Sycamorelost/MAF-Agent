//! 设计审计 / 渲染采集 IPC —— 对应 Rust 侧 commands/design.rs。

import { invoke } from '@tauri-apps/api/core';

export interface DesignViolation {
  file: string;
  line: number;
  /** color / font-size / spacing / radius */
  kind: string;
  value: string;
  snippet: string;
  hint: string;
}

/** 静态设计审计结果(与 Rust `AuditReport` 镜像)。 */
export interface DesignAuditReport {
  root: string;
  files_scanned: number;
  violations: DesignViolation[];
  summary: Record<string, number>;
  missing_states: string[];
  truncated: boolean;
}

export interface ProbeViewport {
  width: number;
  overflow: string[];
  counts: Record<string, number>;
  states: Record<string, boolean | number | string>;
  a11y: unknown[];
  text_sample: string;
}

export interface ProbeA11y {
  available?: boolean;
  violations?: { id?: string; nodes?: number }[];
  [key: string]: unknown;
}

/** 渲染采集结果(与 Rust `ProbeReport` 镜像)。 */
export interface ProbeReport {
  url: string;
  title: string;
  viewports: ProbeViewport[];
  console_errors: string[];
  a11y: ProbeA11y | null;
  notes: string[];
  screenshot: string | null;
}

/** 静态审计工作区;path 省略时审计当前会话工作区。只读,不弹审批。 */
export const devDesignAudit = (path?: string | null, sessionId?: string | null) =>
  invoke<DesignAuditReport>('dev_design_audit', { path: path ?? null, sessionId: sessionId ?? null });

/** 用隐藏 WebView 采集本机页面;capture=true 时短暂显示并截图。 */
export const devPreviewProbe = (url: string, capture = false, sessionId?: string | null) =>
  invoke<ProbeReport>('dev_preview_probe', {
    url,
    capture,
    sessionId: sessionId ?? null,
  });
