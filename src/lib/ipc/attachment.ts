﻿import { invoke } from '@tauri-apps/api/core';

import type { AttachmentMeta } from './types';

// ============ attachment(迭代 D1)============

/** 单附件大小上限,与后端 save_attachment 的 20MB 护栏保持一致。 */
export const MAX_ATTACHMENT_BYTES = 20 * 1024 * 1024;
/** 单条消息附件数量上限,防止 base64 IPC 与请求体无限放大(M-10)。 */
export const MAX_ATTACHMENTS = 10;

/**
 * 校验待加入的附件文件:空文件 / 20MB 上限 / 数量上限。
 * existing 为当前已携带的附件数;返回首个错误信息,null 表示通过。
 */
export function validateAttachmentFiles(
  files: Array<{ name: string; size: number }>,
  existing = 0,
): string | null {
  if (existing + files.length > MAX_ATTACHMENTS) {
    return `最多携带 ${MAX_ATTACHMENTS} 个附件(当前已有 ${existing} 个)`;
  }
  for (const f of files) {
    if (f.size <= 0) return `附件「${f.name}」为空文件`;
    if (f.size > MAX_ATTACHMENT_BYTES) return `附件「${f.name}」超过 20MB 上限`;
  }
  return null;
}

/** File → data URL(base64),供 saveAttachment 使用。 */
export function readFileAsDataURL(f: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(r.result as string);
    r.onerror = () => reject(r.error ?? new Error('读取文件失败'));
    r.readAsDataURL(f);
  });
}

/** 保存附件:base64 → 落盘 data/attachments/{sessionId}/ → 文本类立即提取文本。 */
export const saveAttachment = (sessionId: string, fileName: string, dataBase64: string) =>
  invoke<AttachmentMeta>('save_attachment', { sessionId, fileName, dataBase64 });

/** 从本地绝对路径导入附件(系统拖放 / 工作区插入对话框),后端负责读取与安全校验。 */
export const saveAttachmentFromPath = (sessionId: string, path: string) =>
  invoke<AttachmentMeta>('save_attachment_from_path', { sessionId, path });

/** 读取附件字节返回 data URL(渲染历史图片附件用)。 */
export const readAttachmentData = (path: string) => invoke<string>('read_attachment_data', { path });

// ============ 附件管理中心(迭代 F7)============

export interface AttachmentReference {
  id: string;
  message_id: number;
  session_id: string;
  session_title: string;
  branch_id: string;
  display_name: string;
  created: string;
}

/** 一个内容资产对应一个中心条目，顶层来源是最近引用。 */
export interface AttachmentEntry {
  asset_id: string;
  reference_count: number;
  references: AttachmentReference[];
  available: boolean;
  message_id: number;
  session_id: string;
  session_title: string;
  /** 来源消息所在分支(定位前需切换) */
  branch_id: string;
  /** 来源消息创建时间 */
  created: string;
  /** 解析元数据(未解析 / 图片 / 丢失文件时为 null) */
  parse_lang?: string | null;
  chunk_target?: number | null;
  chunk_overlap?: number | null;
  doc_chars?: number | null;
  page_count?: number | null;
  section_count?: number | null;
  parsed_at?: string | null;
  retrieval_signal?: string | null;
  meta: AttachmentMeta;
}

/** 列出全部历史附件(按消息 id 倒序)。 */
export const listAllAttachments = () => invoke<AttachmentEntry[]>('list_all_attachments');

/** 会话级文档清单条目(系统提示 doc manifest / 附件中心解析信息)。 */
export interface SessionDoc {
  doc_id: string;
  doc_name: string;
  kind: string;
  /** 驻留块数 */
  chunks: number;
  /** 正文字符数 */
  chars: number;
  /** 上传时生成的摘要(可能缺省) */
  summary: string | null;
  /** 首次入库时间 */
  created: string;
}

/** 列出本会话已解析文档(按 doc_id 聚合块数/摘要)。 */
export const listSessionDocs = (sessionId: string) =>
  invoke<SessionDoc[]>('list_session_docs', { sessionId });

/** 引用资产到会话：不复制字节、不重新提取；发送消息时才绑定引用。 */
export const importAttachmentFromCenter = (
  targetSessionId: string,
  sourceMessageId: number,
  assetId: string,
) =>
  invoke<AttachmentMeta>('import_attachment_from_center', {
    targetSessionId,
    sourceMessageId,
    assetId,
  });

/** 显式创建独立物理副本；新 copy id 独立计配额，解析块仍从来源会话复用。 */
export const copyAttachmentFromCenter = (targetSessionId: string, sourceMessageId: number, assetId: string) =>
  invoke<AttachmentMeta>('copy_attachment_from_center', {
    targetSessionId,
    sourceMessageId,
    assetId,
  });

/** 删除一个来源引用；最后引用经确认删除时才清理资产和物理文件。 */
export const deleteAttachment = (messageId: number, path: string) =>
  invoke<void>('delete_attachment', { messageId, path });

/** 批量清理的单条请求 */
export interface BatchDeleteItem {
  message_id: number;
  path: string;
}

/** 批量清理的单条结果(失败项由前端保留) */
export interface BatchDeleteOutcome {
  message_id: number;
  path: string;
  ok: boolean;
  error: string | null;
}

/** 批量删除附件(逐条返回结果,单条失败不影响其他条目)。 */
export const deleteAttachmentsBatch = (items: BatchDeleteItem[]) =>
  invoke<BatchDeleteOutcome[]>('delete_attachments_batch', { items });

/** 重试文本提取(文件仍在时重新解析并刷新元数据)。 */
export const retryAttachmentExtract = (messageId: number, path: string) =>
  invoke<AttachmentMeta>('retry_attachment_extract', { messageId, path });

// ============ 附件拒绝原因留存(F7.1)============

/** 拒绝来源:导入采集阶段 / 后端保存失败 */
export type RejectSource = 'import' | 'save';

/** 待记录的拒绝项 */
export interface AttachmentRejectInput {
  name: string;
  reason: string;
  source: RejectSource;
}

/** 已落盘的拒绝记录(附带会话标题) */
export interface AttachmentRejectEntry {
  time: string;
  session_id: string;
  session_title: string;
  name: string;
  reason: string;
  source: string;
}

/** 拒绝记录列表:总数 + 最新若干条 */
export interface AttachmentRejectList {
  total: number;
  items: AttachmentRejectEntry[];
}

/** 记录导入/保存被拒绝的文件(失败不阻断主流程)。 */
export const recordAttachmentRejects = (sessionId: string, items: AttachmentRejectInput[]) =>
  invoke<void>('record_attachment_rejects', { sessionId, items });

/** 列出最近被拒绝的文件(最新在前)。 */
export const listAttachmentRejects = (limit = 200) =>
  invoke<AttachmentRejectList>('list_attachment_rejects', { limit });

/** 清空拒绝记录。 */
export const clearAttachmentRejects = () => invoke<void>('clear_attachment_rejects');
