//! D-04:逐文件 / 逐 hunk 审阅与回滚 IPC —— 对应 Rust 侧 commands::hunks。

import { invoke } from '@tauri-apps/api/core';

export interface HunkLine {
  /** ' ' 上下文 / '-' 快照侧 / '+' 当前侧 */
  kind: string;
  old_no: number | null;
  new_no: number | null;
  text: string;
}

export interface Hunk {
  id: string;
  old_start: number;
  old_lines: number;
  new_start: number;
  new_lines: number;
  /** 该 hunk 覆盖的变更块标识(c0…),拒绝时原样回传 */
  block_ids: string[];
  lines: HunkLine[];
}

export interface HunkDiff {
  path: string;
  /** true = 文件过大 / 二进制,只能整文件恢复 */
  truncated: boolean;
  additions: number;
  deletions: number;
  note: string | null;
  hunks: Hunk[];
}

export interface HunkApplyReport {
  path: string;
  written: boolean;
  accepted: number;
  rejected: number;
  log_id: string | null;
  note: string | null;
}

export interface HunkUndoReport {
  path: string;
  restored: boolean;
  /** true = 之前已撤销过,本次未写文件 */
  already: boolean;
  note: string | null;
}

export interface HunkLogEntry {
  id: string;
  checkpoint_id: string;
  session_id: string;
  path: string;
  created: string;
  undone: boolean;
  bytes: number;
}

/** 生成「检查点快照 ↔ 当前文件」的 hunk。 */
export const hunkReview = (checkpointId: string, path: string) =>
  invoke<HunkDiff>('hunk_review', { checkpointId, path });

/** 拒绝的变更块还原为快照内容,其余保留当前;写文件前自动备份。 */
export const hunkApply = (checkpointId: string, path: string, reject: string[]) =>
  invoke<HunkApplyReport>('hunk_apply', { checkpointId, path, reject });

/** 撤销一次应用(幂等)。 */
export const hunkUndo = (logId: string) => invoke<HunkUndoReport>('hunk_undo', { logId });

/** 逐 hunk 操作日志(新 → 旧)。 */
export const hunkLog = (sessionId?: string) =>
  invoke<HunkLogEntry[]>('hunk_log', { sessionId: sessionId ?? null });
