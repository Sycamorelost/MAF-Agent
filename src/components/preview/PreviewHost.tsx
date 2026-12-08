import { useEffect, useState } from 'react';

import { buildDescriptor } from '../../lib/preview/descriptor';
import type { DescriptorResult, PreviewTarget } from '../../lib/preview/types';
import {
  fetchContent,
  fetchOffice,
  previewGetAssetInfo,
  previewGetAssetInfoByPath,
  type PreviewContent,
} from '../../lib/preview/content';
import type { OfficeDoc } from '../../lib/preview/office';
import { previewCache } from '../../lib/preview/cache';
import { perfTracker } from '../../lib/perf/marks';
import { fsOpen, fsReveal } from '../../lib/ipc/fs';
import { useWorkspaceStore } from '../../stores/workspace';
import { copyText, formatBytes } from '../../lib/format';

import { PreviewActionBar, type ActionBarHandlers } from './PreviewActionBar';
import { TextRenderer } from './renderers/TextRenderer';
import { MarkdownRenderer } from './renderers/MarkdownRenderer';
import { ImageRenderer } from './renderers/ImageRenderer';
import { MetaRenderer } from './renderers/MetaRenderer';
import { PdfRenderer } from './renderers/PdfRenderer';
import { ZipRenderer } from './renderers/ZipRenderer';
import { HtmlRenderer } from './renderers/HtmlRenderer';
import { DocxRenderer } from './renderers/DocxRenderer';
import { XlsxRenderer } from './renderers/XlsxRenderer';
import { PptxRenderer } from './renderers/PptxRenderer';
import { AudioRenderer } from './renderers/AudioRenderer';
import { VideoRenderer } from './renderers/VideoRenderer';

/** 走后端结构化解析的 Office 格式。 */
const OFFICE_RENDERERS = new Set(['docx', 'xlsx', 'pptx']);

/** PreviewHost 交互层级:决定是否加载完整内容、是否显示重型组件。 */
export type PreviewLevel = 'thumb' | 'docked' | 'focus';

export interface PreviewHostProps {
  /** 统一预览目标 —— 所有入口都构造这个 */
  target: PreviewTarget;
  /** 外部已知的文件元信息(可选,attachment 场景 PreviewHost 内部查询) */
  fileInfo?: { size: number; mime: string; mtimeMs?: number; path?: string };
  /** 交互层级:thumb = 消息内缩略,docked = 右侧停靠,focus = 专注层 */
  level?: PreviewLevel;
  /** 缩略层的字符上限(默认 thumb 读前 2000 字符) */
  thumbChars?: number;
  /** 外部覆盖请求的 renderer(用于 source/view 切换) */
  forcedRenderer?: string;
  className?: string;
}

/** PreviewHost —— 所有预览入口的唯一组件。 */
export function PreviewHost({
  target,
  fileInfo: externalFileInfo,
  level = 'docked',
  thumbChars = 2000,
  className = '',
}: PreviewHostProps) {
  const [loading, setLoading] = useState(true);
  const [descriptorResult, setDescriptorResult] = useState<DescriptorResult | null>(null);
  const [content, setContent] = useState<PreviewContent | null>(null);
  const [office, setOffice] = useState<OfficeDoc | null>(null);
  const [error, setError] = useState<string | null>(null);
  /** 附件场景的物理路径(来自后端元信息),供外部打开/定位使用 */
  const [assetPath, setAssetPath] = useState<string | null>(null);
  /** 手动刷新计数:变化时重跑加载 */
  const [reloadTick, setReloadTick] = useState(0);
  /** 源码/渲染切换 */
  const [sourceMode, setSourceMode] = useState(false);

  // 工作区分栏入口(md/html/txt):把文件作为一格打开
  const openDocPane = useWorkspaceStore((s) => s.openDoc);

  const sessionId = target.session_id ?? null;

  // 把 externalFileInfo 展开成稳定字段,避免新引用触发无限重载
  const fiKey = externalFileInfo
    ? `${externalFileInfo.size}:${externalFileInfo.mime}:${externalFileInfo.mtimeMs ?? ''}`
    : 'none';

  // target + fileInfo 变化时重新加载
  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setOffice(null);

    void (async () => {
      try {
        const t0 = performance.now();
        // 1. 获取文件元信息
        let fi = externalFileInfo;
        if (!fi && target.source === 'attachment') {
          let info;
          if (target.asset_id) {
            info = await previewGetAssetInfo(target.asset_id);
          } else if (target.attachment_path) {
            info = await previewGetAssetInfoByPath(target.attachment_path);
          } else {
            throw new Error('缺少 asset_id 或 attachment_path');
          }
          fi = {
            size: info.size,
            mime: info.mime,
            mtimeMs: info.mtime_ms,
            path: info.stored_path,
          };
        }
        if (!fi) {
          // deliverable 场景:调用方必须提供
          throw new Error('缺少 fileInfo(deliverable 场景需外部传入)');
        }

        if (cancelled) return;
        if (target.source === 'attachment') {
          setAssetPath(fi.path ?? null);
        }

        // 2. 生成 descriptor
        const desc = buildDescriptor(target, fi);
        setDescriptorResult(desc);

        // 3. Office 走后端结构化解析,不把整份文件转 data URL
        if (OFFICE_RENDERERS.has(desc.descriptor.renderer)) {
          const doc = await fetchOffice(target);
          if (cancelled) return;
          setOffice(doc);
          perfTracker.record('preview.load', performance.now() - t0);
          setLoading(false);
          return;
        }

        // 4. 决定预览字符上限(缩略层只取前 N 字符)
        const previewChars = level === 'thumb' ? thumbChars : undefined;

        // 4. 缓存 key
        const cacheKey = `${desc.descriptor.id}:${desc.descriptor.version}:${previewChars ?? 'full'}`;

        // 5. 优先缓存
        const cached = previewCache.get(cacheKey);
        if (cached) {
          setContent(cached as PreviewContent);
          setLoading(false);
          // M6:缓存命中首预览耗时埋点(§9.2 preview.cached ≤300ms)
          perfTracker.record('preview.cached', performance.now() - t0);
          return;
        }

        // 6. live_app 不读盘,直接返回 URL
        if (target.source === 'live_app') {
          const c: PreviewContent = { kind: 'live', url: target.live_url ?? '' };
          setContent(c);
          previewCache.set(cacheKey, c, 0);
          setLoading(false);
          return;
        }

        // 7. fetch 内容
        const c = await fetchContent(target, fi, { previewChars });
        if (c.kind === 'text') {
          previewCache.set(cacheKey, c, c.text.length * 2);
        } else if (c.kind === 'dataUrl') {
          previewCache.set(cacheKey, c, c.dataUrl.length);
        } else if (c.kind === 'zip') {
          previewCache.set(cacheKey, c, c.entries.length * 80);
        }
        if (cancelled) return;
        setContent(c);
        // M6:首次加载耗时埋点(区分缓存/未缓存)
        perfTracker.record('preview.load', performance.now() - t0);
      } catch (err) {
        if (cancelled) return;
        setError(err instanceof Error ? err.message : String(err));
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();

    return () => { cancelled = true; };
  }, [target.asset_id, target.session_id, target.deliverable_path, target.live_url, level, thumbChars, fiKey, reloadTick]);

  // ============ 渲染 ============

  const descriptor = descriptorResult?.descriptor;
  const reason = descriptorResult?.reason;

  // 加载中
  if (loading) {
    return <div className={`preview-host ${className}`}>加载中…</div>;
  }

  // 错误
  if (error || (content && content.kind === 'error')) {
    const errReason = error ?? (content && content.kind === 'error' ? content.reason : '');
    return (
      <div className={`preview-host preview-error ${className}`}>
        <div className="pv-error-title">预览加载失败</div>
        <div className="pv-error-reason">{errReason}</div>
        {descriptor && <MetaRenderer descriptor={descriptor} reason={errReason} />}
      </div>
    );
  }

  if (!descriptor) {
    return <div className={`preview-host ${className}`}>无法生成预览</div>;
  }

  // ============ 操作栏 handlers:只装配真正实现的动作 ============
  const physicalPath =
    target.source === 'attachment'
      ? assetPath
      : target.source === 'deliverable'
        ? target.deliverable_path ?? null
        : null;

  const handlers: ActionBarHandlers = {};
  if (physicalPath) {
    handlers.externalOpen = () => fsOpen(physicalPath, sessionId);
    handlers.revealInFileManager = () => fsReveal(physicalPath, sessionId);
  }
  if (content && content.kind === 'text') {
    const text = content.text;
    handlers.copy = async () => { await copyText(text); };
    if (descriptor.renderer === 'markdown' || descriptor.renderer === 'html') {
      handlers.toggleSource = () => setSourceMode((v) => !v);
    }
  } else if (physicalPath) {
    handlers.copy = async () => { await copyText(physicalPath); };
  }
  handlers.refresh = () => {
    if (content) {
      const cacheKey = `${descriptor.id}:${descriptor.version}:${level === 'thumb' ? thumbChars : 'full'}`;
      previewCache.delete(cacheKey);
    }
    setReloadTick((v) => v + 1);
  };

  // 分发 renderer
  return (
    <div className={`preview-host pv-level-${level} ${className}`}>
      {/* 头部与操作栏作为固定顶栏:弹窗内只让正文滚动。
          thumb 层是消息内缩略图,只保留渲染本体,不重复文件名/操作栏。 */}
      {level !== 'thumb' && (
        <div className="pv-topbar">
          <div className="pv-header">
            <span className="pv-name" title={descriptor.name}>{descriptor.name}</span>
            <span className="pv-renderer-badge">{descriptor.renderer}</span>
            <span className="pv-size">{formatBytes(descriptor.size)}</span>
            {physicalPath && (descriptor.renderer === 'markdown' || descriptor.renderer === 'text') && (
              <button
                type="button"
                className="pv-newwin"
                onClick={() => {
                  // 与 Trae 编辑器组一致:文件作为工作区的一个分栏,与会话混排。
                  // 这里用 hash 跳转而非 useNavigate:预览组件在弹窗/小窗里也可能渲染,不依赖路由上下文。
                  openDocPane({ path: physicalPath, name: descriptor.name, sessionId });
                  if (typeof window !== 'undefined') window.location.hash = '#/workspace';
                }}
                title="在工作区分栏中阅读/编辑"
              >分栏打开</button>
            )}
          </div>
          <PreviewActionBar descriptor={descriptor} handlers={handlers} sourceMode={sourceMode} />
        </div>
      )}
      <div className="pv-body">
        {office
          ? renderOffice(office)
          : content
            ? sourceMode && content.kind === 'text'
              ? <TextRenderer content={content} descriptor={descriptor} />
              : renderPreview(descriptor.renderer, content, descriptor, target, reason)
            : <div className="pv-empty">没有可显示的内容</div>}
      </div>
      {level !== 'thumb' && descriptor.warnings.length > 0 && (
        <div className="pv-warnings">
          {descriptor.warnings.map((w, i) => <span key={i} className="pv-warn-chip">⚠ {w}</span>)}
        </div>
      )}
    </div>
  );
}

function renderOffice(doc: OfficeDoc) {
  switch (doc.kind) {
    case 'docx':
      return <DocxRenderer doc={doc} />;
    case 'xlsx':
      return <XlsxRenderer doc={doc} />;
    case 'pptx':
      return <PptxRenderer doc={doc} />;
  }
}

function renderPreview(
  renderer: string,
  content: PreviewContent,
  descriptor: ReturnType<typeof buildDescriptor>['descriptor'],
  target: PreviewTarget,
  reason?: string,
) {
  switch (renderer) {
    case 'text':
    case 'code':
      return <TextRenderer content={content} descriptor={descriptor} />;
    case 'markdown':
      return <MarkdownRenderer content={content} />;
    case 'image':
      return <ImageRenderer content={content} />;
    case 'pdf':
      return <PdfRenderer content={content} descriptor={descriptor} />;
    case 'html':
      return <HtmlRenderer content={content} isLive={target.source === 'live_app'} />;
    case 'zip':
      return content.kind === 'zip'
        ? (
          <ZipRenderer
            name={content.name}
            entries={content.entries}
            total={content.total}
            truncated={content.truncated}
          />
        )
        : <MetaRenderer descriptor={descriptor} reason={reason ?? 'ZIP 目录读取失败'} />;
    case 'audio':
      return <AudioRenderer content={content} />;
    case 'video':
      return <VideoRenderer content={content} />;
    case 'meta':
    case 'external':
    case 'docx':
    case 'xlsx':
    case 'pptx':
      return <MetaRenderer descriptor={descriptor} reason={reason} />;
    default:
      return <MetaRenderer descriptor={descriptor} reason={reason ?? '未知 renderer'} />;
  }
}
