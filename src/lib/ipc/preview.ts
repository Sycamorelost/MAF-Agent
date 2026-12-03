//! 预览读取 IPC —— PreviewHost 内容链唯一允许直接 invoke 的模块。
//!
//! 附件元信息、附件文本分页、Office 结构化解析、ZIP 目录共用这里的封装;
//! 业务层(components/lib/preview)只消费函数与 DTO,不直接调 Tauri。

import { invoke } from '@tauri-apps/api/core';

// ============ 附件元信息 ============

export interface AssetPreviewInfo {
  asset_id: string;
  stored_path: string;
  display_name: string;
  mime: string;
  size: number;
  mtime_ms: number;
  available: boolean;
}

export const previewGetAssetInfo = (assetId: string) =>
  invoke<AssetPreviewInfo>('preview_get_asset_info', { assetId });

export const previewGetAssetInfoByPath = (path: string) =>
  invoke<AssetPreviewInfo>('preview_get_asset_info_by_path', { path });

// ============ 附件文本分页 ============

export interface PreviewTextPage {
  text: string;
  next_byte: number | null;
  total_bytes: number;
}

export const previewReadAttachmentText = (
  assetId: string,
  byteOffset?: number | null,
  maxChars?: number | null,
) =>
  invoke<PreviewTextPage>('preview_read_attachment_text', {
    assetId,
    byteOffset: byteOffset ?? null,
    maxChars: maxChars ?? null,
  });

// ============ 统一来源输入 ============

export type PreviewReadSource = 'attachment' | 'deliverable';

/** Office / ZIP 等读取命令共用:后端按 source 解析物理路径并做安全校验。 */
export interface PreviewReadInput {
  source: PreviewReadSource;
  asset_id?: string | null;
  path?: string | null;
  session_id?: string | null;
}

// ============ Office 结构化预览 ============

export type DocBlock =
  | { type: 'paragraph'; text: string }
  | { type: 'table'; rows: string[][] };

export interface OfficeSheet {
  name: string;
  rows: string[][];
  total_rows: number;
  total_cols: number;
  truncated: boolean;
}

export interface OfficeSlide {
  index: number;
  texts: string[];
  notes: string[];
}

export type OfficeDoc =
  | { kind: 'docx'; name: string; blocks: DocBlock[]; truncated: boolean }
  | { kind: 'xlsx'; name: string; sheets: OfficeSheet[]; truncated: boolean }
  | { kind: 'pptx'; name: string; slides: OfficeSlide[]; truncated: boolean };

export const previewReadOffice = (input: PreviewReadInput) =>
  invoke<OfficeDoc>('preview_read_office', { input });

// ============ ZIP 目录预览 ============

export interface ZipPreviewEntry {
  path: string;
  size: number;
  compressed: number;
  is_dir: boolean;
}

export interface ZipPreview {
  name: string;
  entries: ZipPreviewEntry[];
  /** 压缩包真实条目总数(可能大于 entries.length) */
  total: number;
  truncated: boolean;
}

export const previewReadZip = (input: PreviewReadInput) =>
  invoke<ZipPreview>('preview_read_zip', { input });

// ============ 二进制预览(非 ZIP / 非文本) ============

export interface BinaryPreview {
  mime: string;
  size: number;
  data_url: string;
}

/** 后端统一读取二进制并返回 data URL(附件/产物/工作区同一套 MIME 与体积护栏)。 */
export const previewReadBinary = (input: PreviewReadInput) =>
  invoke<BinaryPreview>('preview_read_binary', { input });
