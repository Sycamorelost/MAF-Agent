import { useMemo, useState } from 'react';
import * as ipc from '../../lib/ipc';
import type { DeliverableDto } from '../../lib/ipc';
import { extractOutputFiles, outputBaseName } from '../../lib/outputFiles';
import { copyText, formatBytes } from '../../lib/format';
import { useDeliverablesStore } from '../../stores/deliverables';
import { IconCopy, IconChevronDown, IconDoc, IconExternalLink, IconFolder, IconX } from '../icons';
import { PreviewHost } from '../preview/PreviewHost';
import type { PreviewTarget } from '../../lib/preview/types';

/** 卡片数据:后端产物事件优先,正文路径解析兜底时 note/kind 为空。 */
interface CardFile {
  key: string;
  path: string;
  name: string;
  note?: string;
  kind?: string;
  rawKind?: string;
  isImage: boolean;
  size?: number;
  mime?: string;
}

const KIND_LABEL: Record<string, string> = {
  image: '图片',
  doc: '文档',
  sheet: '表格',
  slides: '演示文稿',
  archive: '压缩包',
  text: '文本',
  html: '网页',
  file: '文件',
};

const IMAGE_EXT = /\.(png|jpe?g|gif|webp|bmp|svg)$/i;

function inferMimeFromName(name: string, rawKind?: string): string {
  const lower = name.toLowerCase();
  if (IMAGE_EXT.test(lower)) return 'image/*';
  if (lower.endsWith('.pdf')) return 'application/pdf';
  if (lower.endsWith('.docx')) return 'application/vnd.openxmlformats-officedocument.wordprocessingml.document';
  if (lower.endsWith('.xlsx')) return 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet';
  if (lower.endsWith('.pptx')) return 'application/vnd.openxmlformats-officedocument.presentationml.presentation';
  if (lower.endsWith('.md') || lower.endsWith('.markdown')) return 'text/markdown';
  if (lower.endsWith('.html') || lower.endsWith('.htm')) return 'text/html';
  if (lower.endsWith('.json')) return 'application/json';
  if (rawKind === 'text' || rawKind === 'doc') return 'text/plain';
  return 'application/octet-stream';
}

function fromDeliverable(d: DeliverableDto): CardFile {
  return {
    key: d.path.replace(/\\/g, '/').toLowerCase(),
    path: d.path,
    name: d.name || outputBaseName(d.path),
    note: d.note ?? undefined,
    kind: KIND_LABEL[d.kind] ?? '文件',
    rawKind: d.kind,
    isImage: d.kind === 'image' || IMAGE_EXT.test(d.path),
    size: d.size ?? undefined,
    mime: d.mime ?? undefined,
  };
}

/** 操作:默认应用打开 / 文件管理器定位 / 复制路径 */
function CardActions({ file, sessionId }: { file: CardFile; sessionId?: string }) {
  const [tip, setTip] = useState('');
  const [tipTitle, setTipTitle] = useState('');

  const flash = (text: string, title = '') => {
    setTip(text); setTipTitle(title);
    window.setTimeout(() => { setTip(''); setTipTitle(''); }, 1800);
  };

  return (
    <div className="out-card-actions">
      <button type="button" className="out-act" title="用默认应用打开"
        onClick={() => void ipc.fsOpen(file.path, sessionId).catch(() => flash('打开失败'))}>
        <IconExternalLink size={13} />
      </button>
      <button type="button" className="out-act" title="在文件夹中显示"
        onClick={() => void ipc.fsReveal(file.path, sessionId).catch(() => flash('定位失败'))}>
        <IconFolder size={13} />
      </button>
      <button type="button" className="out-act" title="复制路径"
        onClick={() => void copyText(file.path).then((ok) => flash(ok ? '已复制' : '复制失败', file.path))}>
        <IconCopy size={13} />
      </button>
      {tip && <span className="out-act-tip" title={tipTitle}>{tip}</span>}
    </div>
  );
}

/**
 * 会话产物卡片(M2):
 * 每张卡支持点击弹出 PreviewHost docked 层完整预览。
 * 图片/文本/Markdown 等都走统一入口;Office/表格/PDF 显示 meta 降级信息并引导外部打开。
 */
export function OutputCards({
  content,
  sessionId,
  messageId,
}: {
  content: string;
  sessionId?: string;
  messageId?: number;
}) {
  const all = useDeliverablesStore((s) => (sessionId ? s.bySession[sessionId] : undefined));
  // 产物预览必须带上 fileInfo:PreviewHost 只在 attachment 场景自己查元信息,
  // deliverable/workspace 场景缺了它就直接报"缺少 fileInfo",弹层永远打不开。
  const [openPreview, setOpenPreview] = useState<{
    target: PreviewTarget;
    info: { size: number; mime: string };
  } | null>(null);

  const files = useMemo(() => {
    const out: CardFile[] = [];
    const seen = new Set<string>();
    for (const d of all ?? []) {
      if (messageId == null || d.message_id !== messageId) continue;
      const c = fromDeliverable(d);
      if (seen.has(c.key)) continue;
      seen.add(c.key);
      out.push(c);
    }
    if (out.length === 0) {
      for (const f of extractOutputFiles(content)) {
        const key = f.path.replace(/\\/g, '/').toLowerCase();
        if (seen.has(key)) continue;
        seen.add(key);
        out.push({ key, path: f.path, name: f.name, isImage: f.isImage });
      }
    }
    return out;
  }, [all, messageId, content]);

  const [expanded, setExpanded] = useState(false);
  if (files.length === 0) return null;

  const MAX_VISIBLE = 5;
  const tooMany = files.length > MAX_VISIBLE;
  const head = tooMany ? files.slice(0, MAX_VISIBLE) : files;
  const tail = tooMany ? files.slice(MAX_VISIBLE) : [];

  const buildTarget = (f: CardFile): PreviewTarget => ({
    source: 'deliverable',
    deliverable_path: f.path,
    session_id: sessionId,
    display_name: f.name,
    requested_mode: 'auto',
  });

  const buildFileInfo = (f: CardFile) => ({
    size: f.size ?? 0,
    mime: f.mime ?? inferMimeFromName(f.name, f.rawKind),
  });

  /** 打开弹层的唯一入口:target 与 fileInfo 必须成对出现。 */
  const open = (f: CardFile) => setOpenPreview({ target: buildTarget(f), info: buildFileInfo(f) });

  const renderItem = (f: CardFile) => {
    if (f.isImage) {
      return (
        <div key={f.key} className="out-card">
          <button
            type="button"
            style={{ display: 'block', flex: 'none', padding: 0, lineHeight: 0, cursor: 'pointer', border: 'none', background: 'transparent' }}
            onClick={() => open(f)}
            title="点击预览"
          >
            <PreviewHost
              target={buildTarget(f)}
              fileInfo={buildFileInfo(f)}
              level="thumb"
              thumbChars={0}
              className="out-thumb-host"
            />
          </button>
          <span className="out-card-info">
            <span className="out-card-name" title={f.path}>{f.name}</span>
            <span className="out-card-kind">{f.kind ?? '图片'}</span>
          </span>
          <CardActions file={f} sessionId={sessionId} />
        </div>
      );
    }
    return (
      <div
        key={f.key}
        className="out-list-row"
        title="点击预览"
        onClick={() => open(f)}
        style={{ cursor: 'pointer' }}
      >
        <IconDoc size={14} />
        <span className="out-list-name">{f.name}</span>
        <span className="out-list-path" title={f.path}>{outputDirPath(f.path)}</span>
        <span className="out-list-kind">{f.kind ?? '文件'}</span>
        <span className="out-list-size">{f.size ? formatBytes(f.size) : ''}</span>
        <CardActions file={f} sessionId={sessionId} />
      </div>
    );
  };

  return (
    <>
      <div className="out-list">
        {head.map(renderItem)}
        {tooMany && (
          <div className={`out-list-more${expanded ? ' open' : ''}`}>
            <div className="out-list-more-inner">{tail.map(renderItem)}</div>
          </div>
        )}
        {tooMany && (
          <button
            type="button"
            className={`out-list-toggle${expanded ? ' is-expanded' : ''}`}
            title={expanded ? `收起 ${files.length - MAX_VISIBLE} 个文件` : `展开 ${files.length - MAX_VISIBLE} 个更多文件`}
            aria-label={expanded ? `收起 ${files.length - MAX_VISIBLE} 个文件` : `展开 ${files.length - MAX_VISIBLE} 个更多文件`}
            aria-expanded={expanded}
            onClick={() => setExpanded((v) => !v)}
          >
            <IconChevronDown size={10} className="out-list-arrow" />
          </button>
        )}
      </div>
      {openPreview && (
        <div className="pv-modal-backdrop" onClick={() => setOpenPreview(null)}>
          <div className="pv-bubble-modal" onClick={(e) => e.stopPropagation()}>
            <button
              type="button"
              className="pv-bubble-x"
              aria-label="关闭预览"
              title="关闭预览"
              onClick={() => setOpenPreview(null)}
            >
              <IconX size={14} />
            </button>
            <PreviewHost
              target={openPreview.target}
              fileInfo={openPreview.info}
              level="docked"
            />
          </div>
        </div>
      )}
    </>
  );
}

/** 从完整路径提取"目录/子目录"部分。 */
function outputDirPath(fullPath: string): string {
  const norm = fullPath.replace(/\\/g, '/');
  const lastSlash = norm.lastIndexOf('/');
  if (lastSlash <= 0) return '';
  const dir = norm.slice(0, lastSlash);
  const parts = dir.split('/');
  return parts.slice(-2).join('/');
}
