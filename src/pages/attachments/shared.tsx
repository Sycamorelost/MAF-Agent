//! 附件中心共享常量与纯展示辅助(类型标签 / 图标 / 格式化 / 分组 key)。

import type { AttachmentEntry, AttachmentMeta } from '../../lib/ipc';
import {
  IconAttach,
  IconClipboardList,
  IconDoc,
  IconFileText,
  IconImage,
} from '../../components/icons';

export type Kind = AttachmentMeta['kind'];

export const KIND_LABEL: Record<Kind, string> = {
  image: '图片',
  docx: '文档',
  xlsx: '表格',
  pdf: 'PDF',
  pptx: '演示',
  epub: '电子书',
  html: '网页',
  text: '文本',
  other: '其他',
};

export const KIND_FILTERS: Array<{ key: 'all' | Kind; label: string }> = [
  { key: 'all', label: '全部' },
  { key: 'image', label: '图片' },
  { key: 'docx', label: '文档' },
  { key: 'xlsx', label: '表格' },
  { key: 'pdf', label: 'PDF' },
  { key: 'pptx', label: '演示' },
  { key: 'epub', label: '电子书' },
  { key: 'html', label: '网页' },
  { key: 'text', label: '文本' },
  { key: 'other', label: '其他' },
];

export function KindIcon({ kind, size = 26 }: { kind: Kind; size?: number }) {
  switch (kind) {
    case 'image':
      return <IconImage size={size} strokeWidth={1.2} />;
    case 'xlsx':
      return <IconClipboardList size={size} strokeWidth={1.2} />;
    case 'text':
      return <IconFileText size={size} strokeWidth={1.2} />;
    case 'docx':
    case 'pdf':
    case 'pptx':
    case 'epub':
    case 'html':
      return <IconDoc size={size} strokeWidth={1.2} />;
    default:
      return <IconAttach size={size} strokeWidth={1.2} />;
  }
}

/** 体积文案与时间格式化复用全局唯一实现,避免各页显示口径不一致。 */
export { formatBytes as fmtSize } from '../../lib/format';

const AUDIO_EXT = /\.(wav|mp3|ogg|flac|m4a|aac)$/i;
const VIDEO_EXT = /\.(mp4|webm|mov|m4v|avi)$/i;

/** 附件 kind 不含音视频,按扩展名判断是否可用媒体播放器预览。 */
export function mediaKindOf(name: string): 'audio' | 'video' | null {
  if (AUDIO_EXT.test(name)) return 'audio';
  if (VIDEO_EXT.test(name)) return 'video';
  return null;
}

/** 时间统一走 lib/time(内部按后端 SQLite 时间格式解析)。 */
export { fmtDateTime as fmtDate, fmtShortDate } from '../../lib/time';

/** 中心卡片按内容资产标识，不再用消息和路径制造新身份。 */
export const delKey = (e: AttachmentEntry) => e.asset_id;

export interface AttachmentGroup {
  sessionId: string;
  title: string;
  items: AttachmentEntry[];
}

/** 文本提取失败且可重试(图片/其他格式本就不做文本提取)。 */
export const canRetryExtract = (e: AttachmentEntry) =>
  e.available && !!e.meta.extract_note && e.meta.kind !== 'image' && e.meta.kind !== 'other';

/** 拒绝来源中文标签 */
export const rejectSourceLabel = (source: string) => {
  switch (source) {
    case 'save':
      return '保存失败';
    default:
      return '导入拒绝';
  }
};
