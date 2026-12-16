//! D-03:本地 Git 面板 IPC —— 对应 Rust 侧 commands::gitpanel。
//!
//! 全部只操作本机仓库;不 push、不调 PR/CI、不自动合并。
//! 未安装 Git 或非仓库时 `gitStatus` 返回可降级状态(available=false),不抛异常。

import { invoke } from '@tauri-apps/api/core';

/** 状态列表里的一个文件(仓库相对路径,统一 `/`)。 */
export interface GitFileEntry {
  path: string;
  /** 重命名前的路径 */
  orig_path: string | null;
  /** 暂存区状态码(M/A/D/R/./?) */
  index_status: string;
  /** 工作区状态码 */
  worktree_status: string;
  conflict: boolean;
}

/** 仓库状态快照。 */
export interface GitRepoStatus {
  /** Git 可执行且目录是仓库 */
  available: boolean;
  is_repo: boolean;
  root: string;
  branch: string;
  detached: boolean;
  ahead: number;
  behind: number;
  staged: GitFileEntry[];
  unstaged: GitFileEntry[];
  untracked: GitFileEntry[];
  conflicted: GitFileEntry[];
  /** 降级说明(未安装 Git / 非仓库) */
  message: string | null;
}

export interface GitDiffLine {
  /** ' ' 上下文 / '+' 新增 / '-' 删除 */
  kind: string;
  text: string;
}

export interface GitHunk {
  index: number;
  header: string;
  old_start: number;
  old_lines: number;
  new_start: number;
  new_lines: number;
  lines: GitDiffLine[];
}

export interface GitFileDiff {
  path: string;
  old_path: string | null;
  binary: boolean;
  /** 超过 512KB 只保留头部 */
  truncated: boolean;
  additions: number;
  deletions: number;
  hunks: GitHunk[];
  note: string | null;
}

export interface GitCommitEntry {
  hash: string;
  short: string;
  author: string;
  date: string;
  subject: string;
}

export interface GitStashEntry {
  index: number;
  name: string;
  subject: string;
}

export interface GitBlameLine {
  line: number;
  short: string;
  author: string;
  content: string;
}

export interface GitConflictBlock {
  start_line: number;
  end_line: number;
  ours: string;
  theirs: string;
}

export const gitStatus = (sessionId: string) => invoke<GitRepoStatus>('git_status', { sessionId });

/** 单文件差异;`staged` = HEAD → 索引,否则索引 → 工作区。 */
export const gitDiff = (sessionId: string, path: string, staged: boolean) =>
  invoke<GitFileDiff>('git_diff', { sessionId, path, staged });

export const gitLog = (sessionId: string, limit?: number) =>
  invoke<GitCommitEntry[]>('git_log', { sessionId, limit: limit ?? null });

export const gitStage = (sessionId: string, paths: string[]) =>
  invoke<void>('git_stage', { sessionId, paths });

export const gitUnstage = (sessionId: string, paths: string[]) =>
  invoke<void>('git_unstage', { sessionId, paths });

export const gitCommit = (sessionId: string, message: string) =>
  invoke<GitCommitEntry>('git_commit', { sessionId, message });

export const gitBranchCreate = (sessionId: string, name: string, checkout: boolean) =>
  invoke<void>('git_branch_create', { sessionId, name, checkout });

export const gitCheckout = (sessionId: string, name: string) =>
  invoke<void>('git_checkout', { sessionId, name });

/** 依据暂存区生成提交信息(纯本地规则,不调用模型)。 */
export const gitCommitMessageSuggest = (sessionId: string) =>
  invoke<string>('git_commit_message_suggest', { sessionId });

export const gitStashList = (sessionId: string) => invoke<GitStashEntry[]>('git_stash_list', { sessionId });

/** 恢复 stash;`drop` 为真时同时删除该条记录。 */
export const gitStashRestore = (sessionId: string, index: number, drop: boolean) =>
  invoke<void>('git_stash_restore', { sessionId, index, drop });

export const gitBlame = (sessionId: string, path: string, maxLines?: number) =>
  invoke<GitBlameLine[]>('git_blame', { sessionId, path, maxLines: maxLines ?? null });

/** 读取文件里的冲突块;无冲突返回空数组。 */
export const gitConflicts = (sessionId: string, path: string) =>
  invoke<GitConflictBlock[]>('git_conflicts', { sessionId, path });
