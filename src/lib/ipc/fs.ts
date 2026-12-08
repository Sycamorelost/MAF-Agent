import { invoke } from '@tauri-apps/api/core';

/** 工作区(相对路径基准目录)相关 IPC。 */

export interface FsWriteResult {
  rel: string;
  bytes: number;
  backup_id: string | null;
}

export interface FsBackup {
  id: string;
  rel: string;
  created: string;
  bytes: number;
  existed: boolean;
  /** V28/P8:归属会话 id(旧备份没有 → null) */
  session_id: string | null;
  /** V28/P8:归属文件夹 id(旧备份没有 → null) */
  folder_id: string | null;
}

export const fsWorkspaceInfo = () =>
  invoke<{ root: string; backups: string }>('fs_workspace_info');

/** 列出备份。sessionId 为字符串时只返回该会话的备份;null 时返回全部(全局回退)。 */
export const fsBackupList = (sessionId?: string | null) =>
  invoke<FsBackup[]>('fs_backup_list', { sessionId: sessionId ?? null });

export const fsRestore = (id: string, sessionId?: string | null) =>
  invoke<string>('fs_restore', { id, sessionId: sessionId ?? null });

export const fsOpenWorkspace = () => invoke<void>('fs_open_workspace');

/** 弹出系统文件夹选择器,返回选中的目录路径(用于设置默认工作区)。 */
export const fsPickWorkspaceDir = () => invoke<string | null>('fs_pick_workspace_dir');

export const fsOpenBackups = () => invoke<void>('fs_open_backups');

// ============ P6 检查器 ============

/** 目录条目(fs_list;rel 为相对工作区的路径)。 */
export interface FsEntry {
  name: string;
  rel: string;
  is_dir: boolean;
  bytes: number;
}

/** 列出工作区目录(缺省为根目录)。 */
export const fsList = (rel?: string, sessionId?: string | null) =>
  invoke<FsEntry[]>('fs_list', { rel: rel ?? null, sessionId: sessionId ?? null });

/** 读取文本文件(默认上限 20 万字符;offset 分页续读;相对路径按会话工作区解析)。 */
export const fsReadText = (
  path: string,
  offset?: number,
  maxChars?: number,
  sessionId?: string | null,
) =>
  invoke<string>('fs_read_text', {
    path,
    offset: offset ?? null,
    maxChars: maxChars ?? null,
    sessionId: sessionId ?? null,
  });

/** 读取备份内容(diff 视图用;仅文本,截断 20 万字符)。 */
export const fsBackupRead = (id: string) => invoke<string>('fs_backup_read', { id });

/** 写入文本(自动建父目录;覆盖前备份)。 */
export const fsWriteText = (path: string, content: string, sessionId?: string | null) =>
  invoke<FsWriteResult>('fs_write_text', { path, content, sessionId: sessionId ?? null });

/** 删除文件(先备份)。 */
export const fsDelete = (path: string, sessionId?: string | null) =>
  invoke<FsWriteResult>('fs_delete', { path, sessionId: sessionId ?? null });

export interface FsSnapshot {
  text: string;
  bytes: number;
}

/**
 * 精确读取整份文本(变更集冲突检测用)。
 * 不存在返回 null;超过上限直接报错,不会返回截断内容。
 */
export const fsReadSnapshot = (path: string, sessionId?: string | null, maxBytes?: number) =>
  invoke<FsSnapshot | null>('fs_read_snapshot', {
    path,
    maxBytes: maxBytes ?? null,
    sessionId: sessionId ?? null,
  });

/** 在系统文件管理器中定位文件(目录直接打开)。传入会话 id 时按该会话工作区解析相对路径。 */
export const fsReveal = (path: string, sessionId?: string | null) =>
  invoke<void>('fs_reveal', { path, sessionId: sessionId ?? null });

/** 用系统默认应用打开文件。 */
export const fsOpen = (path: string, sessionId?: string | null) =>
  invoke<void>('fs_open', { path, sessionId: sessionId ?? null });

/** 读取图片为 data URL(会话产物预览;仅图片且 ≤8MB)。 */
export const fsReadDataUrl = (path: string, sessionId?: string | null) =>
  invoke<string>('fs_read_data_url', { path, sessionId: sessionId ?? null });
