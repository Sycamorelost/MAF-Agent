//! PreviewHost 内容读取层 —— 按 source 路由到对应 IPC。
//!
//! 设计原则:
//! - 每个入口只构造 PreviewTarget,不各自决定读盘方式
//! - 附件元信息 / ZIP / Office 由 `lib/ipc/preview.ts` 统一封装,后端按 source 校验
//! - deliverable / workspace 文本与非 ZIP 二进制复用现有 fsReadText / fsReadDataUrl
//! - live_app 不读盘,直接返回 URL
//! - 所有二进制内容返回 data URL,文本内容返回纯文本(带截断标记)

import { fsReadText } from '../ipc/fs';
import {
  previewGetAssetInfo,
  previewGetAssetInfoByPath,
  previewReadAttachmentText,
  previewReadBinary,
  previewReadOffice,
  previewReadZip,
  type OfficeDoc,
  type PreviewReadInput,
  type ZipPreviewEntry,
} from '../ipc/preview';

import type { PreviewTarget } from './types';

export { previewGetAssetInfo, previewGetAssetInfoByPath } from '../ipc/preview';
export type { AssetPreviewInfo, PreviewTextPage } from '../ipc/preview';

// ============ 统一返回类型 ============

export type PreviewContent =
  | { kind: 'text'; text: string; truncated: boolean }
  | { kind: 'dataUrl'; dataUrl: string }
  | { kind: 'zip'; name: string; entries: ZipPreviewEntry[]; total: number; truncated: boolean }
  | { kind: 'live'; url: string }
  | { kind: 'error'; reason: string };

export interface ContentFetchOptions {
  /** 缩略层:只读前 N 字符;默认 undefined = 全量 */
  previewChars?: number;
  /** 允许的最大文件字节数(超过则返回 error,防止 IPC 爆炸) */
  maxBytes?: number;
  /** session_id 覆盖(deliverable 路由用) */
  sessionId?: string | null;
}

// ============ 辅助:文本 / ZIP 判定 ============

const TEXT_EXTS = new Set([
  'md', 'markdown', 'txt', 'log', 'json', 'yaml', 'yml', 'toml', 'xml',
  'html', 'htm', 'css', 'scss', 'less', 'js', 'jsx', 'ts', 'tsx',
  'py', 'rs', 'go', 'java', 'c', 'h', 'cpp', 'cc', 'hpp', 'cs',
  'rb', 'php', 'sh', 'bat', 'ps1', 'sql', 'conf', 'env', 'ini',
  'csv', 'tsv', 'diff', 'patch',
]);

const ZIP_MIMES = new Set(['application/zip', 'application/x-zip-compressed']);

export function isTextLike(name: string, mime: string): boolean {
  const lower = name.toLowerCase();
  const ext = lower.split('.').pop() ?? '';
  if (TEXT_EXTS.has(ext)) return true;
  if (mime.startsWith('text/')) return true;
  if (mime.startsWith('application/json')) return true;
  if (mime.startsWith('application/xml')) return true;
  return false;
}

export function extOf(name: string): string {
  const i = name.lastIndexOf('.');
  return i >= 0 ? name.slice(i + 1).toLowerCase() : '';
}

/** 只有真正的 ZIP 走目录预览;7z/rar 等无解析器的格式交给 meta。 */
export function isZipLike(name: string, mime: string): boolean {
  return extOf(name) === 'zip' || ZIP_MIMES.has(mime.toLowerCase());
}

// ============ 主入口 ============

/**
 * 获取 PreviewTarget 的可读内容。
 *
 * 返回值由 PreviewHost 按 descriptor.renderer 分发渲染:
 * - text/code/markdown → content.kind==='text'
 * - zip                → content.kind==='zip'
 * - image/pdf/音视频    → content.kind==='dataUrl'
 * - live_app           → content.kind==='live'
 * - 任何失败           → content.kind==='error'
 */
export async function fetchContent(
  target: PreviewTarget,
  fileInfo: { size: number; mime: string; path?: string; mtimeMs?: number },
  options: ContentFetchOptions = {},
): Promise<PreviewContent> {
  const { maxBytes } = options;

  // 尺寸护栏
  const max = maxBytes ?? 10 * 1024 * 1024; // 10MB
  if (fileInfo.size > max) {
    return { kind: 'error', reason: `文件 ${(fileInfo.size / 1024 / 1024).toFixed(1)}MB 超过 ${(max / 1024 / 1024).toFixed(0)}MB 上限` };
  }

  try {
    // ZIP 不分文本/二进制,统一走后端目录预览(三种来源同一命令)
    if (target.source !== 'live_app' && isZipLike(target.display_name, fileInfo.mime)) {
      const input = readInputOf(target);
      if (!input) return { kind: 'error', reason: '当前来源不支持 ZIP 预览' };
      const zip = await previewReadZip(input);
      return {
        kind: 'zip',
        name: zip.name,
        entries: zip.entries,
        total: zip.total,
        truncated: zip.truncated,
      };
    }

    switch (target.source) {
      case 'attachment':
        return fetchAttachmentContent(target, fileInfo, options);
      case 'deliverable':
        return fetchDeliverableContent(target, fileInfo, options);
      case 'live_app':
        return { kind: 'live', url: target.live_url ?? '' };
      default:
        return { kind: 'error', reason: `未知 source: ${(target as { source?: string }).source}` };
    }
  } catch (err) {
    return { kind: 'error', reason: err instanceof Error ? err.message : String(err) };
  }
}

// ============ 来源 → 后端读取输入 ============

/** 把 PreviewTarget 映射成后端 `PreviewReadInput`;实时页面没有物理文件。 */
export function readInputOf(target: PreviewTarget): PreviewReadInput | null {
  switch (target.source) {
    case 'attachment':
      return {
        source: 'attachment',
        asset_id: target.asset_id ?? null,
        path: target.attachment_path ?? null,
        session_id: target.session_id ?? null,
      };
    case 'deliverable':
      return {
        source: 'deliverable',
        path: target.deliverable_path ?? null,
        session_id: target.session_id ?? null,
      };
    default:
      return null;
  }
}

// ============ 分源路由 ============

async function fetchAttachmentContent(
  target: PreviewTarget,
  _fileInfo: { size: number; mime: string },
  options: ContentFetchOptions,
): Promise<PreviewContent> {
  // 支持两种标识:asset_id 优先,attachment_path 反查
  let info;
  if (target.asset_id) {
    info = await previewGetAssetInfo(target.asset_id);
  } else if (target.attachment_path) {
    info = await previewGetAssetInfoByPath(target.attachment_path);
  } else {
    return { kind: 'error', reason: '缺少 asset_id 或 attachment_path' };
  }
  if (!info.available) {
    return { kind: 'error', reason: '附件已丢失或被删除' };
  }

  const name = info.display_name;
  const mime = info.mime;

  // 文本类:走 Rust 端分页 IPC(真正按 byte_offset 续读)
  if (isTextLike(name, mime)) {
    const page = await previewReadAttachmentText(
      info.asset_id,
      0,
      options.previewChars ?? 200_000,
    );
    return {
      kind: 'text',
      text: page.text,
      truncated: page.next_byte != null,
    };
  }

  // 二进制:统一走后端(三种来源同一套 MIME 与体积护栏)
  const input = readInputOf(target);
  if (!input) return { kind: 'error', reason: '当前来源不支持二进制读取' };
  const bin = await previewReadBinary(input);
  return { kind: 'dataUrl', dataUrl: bin.data_url };
}

async function fetchDeliverableContent(
  target: PreviewTarget,
  fileInfo: { size: number; mime: string },
  options: ContentFetchOptions,
): Promise<PreviewContent> {
  if (!target.deliverable_path) {
    return { kind: 'error', reason: '缺少 deliverable_path' };
  }
  const name = target.display_name;
  const sessionId = options.sessionId ?? target.session_id ?? null;

  if (isTextLike(name, fileInfo.mime)) {
    const text = await fsReadText(
      target.deliverable_path,
      undefined,
      options.previewChars,
      sessionId,
    );
    return { kind: 'text', text, truncated: !!options.previewChars && text.length >= options.previewChars };
  }

  const bin = await previewReadBinary(readInputOf(target)!);
  return { kind: 'dataUrl', dataUrl: bin.data_url };
}

/** Office 结构化读取:docx/xlsx/pptx 不走 data URL,直接拿 DTO。 */
export function fetchOffice(target: PreviewTarget): Promise<OfficeDoc> {
  const input = readInputOf(target);
  if (!input) {
    return Promise.reject(new Error('实时页面不支持 Office 预览'));
  }
  return previewReadOffice(input);
}
