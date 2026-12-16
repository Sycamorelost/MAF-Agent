import { invoke } from '@tauri-apps/api/core';

/** 后端「静默失败」计数(P2):事件发送 / 会话事件落库 / MCP 审计写入。 */
export interface FailureCounts {
  emit: number;
  event_log: number;
  audit: number;
}

/** 读取累计失败计数(只读;仅用于「关于」页在计数非 0 时提示)。 */
export const getFailureCounts = () => invoke<FailureCounts>('diagnostics_failure_counts');

/** W2.6 诊断包结果(只含路径、大小与统计,不含文件内容)。 */
export interface DiagnosticsBundle {
  path: string;
  name: string;
  bytes: number;
  files: number;
  redactions: number;
}

/** 生成脱敏诊断包(白名单设置 + 日志尾部),创建后在文件管理器中打开目录。 */
export const createDiagnosticsBundle = () => invoke<DiagnosticsBundle>('diagnostics_create_bundle');
