import { useEffect, useRef, useState } from 'react';
import pdfWorkerUrl from 'pdfjs-dist/build/pdf.worker.min.mjs?url';

import type { PreviewContent } from '../../../lib/preview/content';
import type { PreviewDescriptor } from '../../../lib/preview/types';

interface Props {
  content: PreviewContent;
  descriptor: PreviewDescriptor;
  pageIndex?: number;
  onPageChange?: (page: number, total: number) => void;
}

/** 解析/渲染超时:避免 worker 异常时永久停留在“加载中”。 */
const LOAD_TIMEOUT_MS = 20000;

function withTimeout<T>(p: Promise<T>, ms: number, what: string): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const t = setTimeout(() => reject(new Error(`${what}超过 ${ms / 1000}s 未完成`)), ms);
    p.then(
      (v) => { clearTimeout(t); resolve(v); },
      (e) => { clearTimeout(t); reject(e instanceof Error ? e : new Error(String(e))); },
    );
  });
}

/**
 * PDF renderer(pdf.js v4)。
 *
 * 只渲染第一页做缩略;完整 PDF 走 pdf.js 分页预览(需 worker)。
 * dataUrl 来源:二进制 content.kind==='dataUrl'。
 */
export function PdfRenderer({ content, descriptor }: Props) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [pageCount, setPageCount] = useState(0);
  const [err, setErr] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    let cancelled = false;
    let doc: { destroy: () => Promise<void> } | null = null;
    if (content.kind !== 'dataUrl') {
      setLoading(false);
      return;
    }

    async function render() {
      try {
        setLoading(true);
        // 动态 import,避免非 PDF 场景也加载 pdf.js
        const pdfjs = await import('pdfjs-dist');
        // workerSrc 交给 pdf.js 自己建 Worker:worker 启动失败时会自动回退主线程
        pdfjs.GlobalWorkerOptions.workerSrc = pdfWorkerUrl;

        const base64 = content.kind === 'dataUrl' ? content.dataUrl.split(',')[1] ?? '' : '';
        const binary = atob(base64);
        const bytes = new Uint8Array(binary.length);
        for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);

        const task = pdfjs.getDocument({ data: bytes });
        const document_ = await withTimeout(task.promise, LOAD_TIMEOUT_MS, '解析 PDF ');
        doc = document_;
        if (cancelled) return;
        setPageCount(document_.numPages);

        // 渲染第 1 页
        const page = await document_.getPage(1);
        if (cancelled) return;
        const canvas = canvasRef.current;
        if (!canvas) return;
        const ctx = canvas.getContext('2d');
        if (!ctx) return;
        const viewport = page.getViewport({ scale: 1.2 });
        canvas.width = viewport.width;
        canvas.height = viewport.height;
        await withTimeout(
          page.render({ canvasContext: ctx, viewport }).promise,
          LOAD_TIMEOUT_MS,
          '渲染 PDF 首页',
        );
        if (cancelled) return;
        setLoading(false);
      } catch (e) {
        if (cancelled) return;
        setErr(e instanceof Error ? e.message : String(e));
        setLoading(false);
      }
    }
    void render();
    return () => {
      cancelled = true;
      // 释放 worker 与页面缓存,避免重复预览持续占用内存
      void doc?.destroy().catch(() => {});
      doc = null;
    };
  }, [content]);

  if (content.kind !== 'dataUrl') return null;

  return (
    <div className="pv-pdf">
      {loading && <div className="pv-loading">PDF 加载中…</div>}
      {err && <div className="pv-error">PDF 加载失败: {err}</div>}
      {/* canvas 必须在加载阶段就挂载,否则绘制时拿不到 ref */}
      {!err && <canvas ref={canvasRef} className="pv-pdf-page" />}
      <div className="pv-pdf-meta">
        <span>{descriptor.name}</span>
        {pageCount > 0 && <span className="pv-pdf-pages">共 {pageCount} 页(显示第 1 页)</span>}
      </div>
    </div>
  );
}
