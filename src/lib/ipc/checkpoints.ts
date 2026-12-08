//! N2:会话文件检查点 IPC —— 对应 Rust 侧 commands::checkpoints。

import { invoke } from '@tauri-apps/api/core';

export interface SnapshotFile {
  /** 相对工作区根,统一 `/`。 */
  rel: string;
  size: number;
}

export interface Checkpoint {
  id: string;
  session_id: string;
  branch_id: string;
  message_id: string | null;
  label: string;
  created: string;
  git_head: string | null;
  size_bytes: number;
  /** false = 超过 50MB,仅保存清单,不可完整回滚 */
  complete: boolean;
  files: SnapshotFile[];
}

export interface RestoreReport {
  restored: number;
  deleted: number;
  skipped: string[];
}

/** 创建检查点(只快照本轮被写工具改过的文件);无写入时返回 null。 */
export const checkpointCreate = (
  sessionId: string,
  branchId: string | undefined,
  messageId: string | null,
  label: string,
) =>
  invoke<Checkpoint | null>('checkpoint_create', {
    sessionId,
    branchId: branchId ?? null,
    messageId,
    label,
  });

export const checkpointList = (sessionId: string, branchId?: string) =>
  invoke<Checkpoint[]>('checkpoint_list', { sessionId, branchId: branchId ?? null });

export const checkpointRestore = (id: string) =>
  invoke<RestoreReport>('checkpoint_restore', { id });

/** 恢复到某条消息之前最近的检查点;没有可用检查点时返回 null。 */
export const checkpointRestoreToMessage = (
  sessionId: string,
  branchId: string | undefined,
  messageId: number,
) =>
  invoke<RestoreReport | null>('checkpoint_restore_to_message', {
    sessionId,
    branchId: branchId ?? null,
    messageId,
  });

export const checkpointDelete = (id: string) =>
  invoke<void>('checkpoint_delete', { id });
