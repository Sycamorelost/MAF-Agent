import { invoke } from '@tauri-apps/api/core';

/** W6 D-01:笔记 / 产物版本历史 IPC。 */

export interface VersionMeta {
  id: number;
  kind: string;
  doc_id: string;
  label: string;
  source_path: string;
  file: string;
  size: number;
  checksum: string;
  note: string;
  created: string;
}

export interface VersionDiffLine {
  /** ' ' 上下文 / '-' 旧版 / '+' 新版 */
  kind: string;
  old_no: number | null;
  new_no: number | null;
  text: string;
}

export interface VersionDiffHunk {
  id: string;
  old_start: number;
  old_lines: number;
  new_start: number;
  new_lines: number;
  block_ids: string[];
  lines: VersionDiffLine[];
}

export interface VersionDiff {
  version: VersionMeta;
  /** null = 与当前文件比较 */
  base: VersionMeta | null;
  additions: number;
  deletions: number;
  truncated: boolean;
  note: string | null;
  hunks: VersionDiffHunk[];
}

export interface VersionRestoreReport {
  path: string;
  restored: boolean;
  snapshot_id: number | null;
  note: string | null;
}

export interface VersionConfig {
  /** 保存时自动快照(默认关闭) */
  auto_snapshot: boolean;
  /** 每个文档保留份数 */
  keep: number;
  /** 两次自动快照的最短间隔(分钟) */
  min_interval_minutes: number;
}

export const docVersionSettingsGet = () => invoke<VersionConfig>('doc_version_settings_get');

export const docVersionSettingsSave = (config: VersionConfig) =>
  invoke<VersionConfig>('doc_version_settings_save', { config });

export interface SnapshotRequest {
  kind: 'note' | 'deliverable';
  docId: string;
  path: string;
  label: string;
  note?: string;
  sessionId?: string;
}

/** 手动保存当前文件的一份版本快照。 */
export const docVersionSnapshot = (req: SnapshotRequest) =>
  invoke<VersionMeta>('doc_version_snapshot', {
    kind: req.kind,
    docId: req.docId,
    path: req.path,
    label: req.label,
    note: req.note ?? '手动快照',
    sessionId: req.sessionId ?? null,
  });

export const docVersionList = (kind: string, docId: string) =>
  invoke<VersionMeta[]>('doc_version_list', { kind, docId });

export const docVersionRead = (versionId: number) => invoke<string>('doc_version_read', { versionId });

/** baseId 为空时与当前文件比较。 */
export const docVersionDiff = (versionId: number, baseId: number | null) =>
  invoke<VersionDiff>('doc_version_diff', { versionId, baseId });

export const docVersionRestore = (versionId: number, sessionId?: string) =>
  invoke<VersionRestoreReport>('doc_version_restore', {
    versionId,
    sessionId: sessionId ?? null,
  });

export const docVersionDelete = (versionId: number) => invoke<void>('doc_version_delete', { versionId });
