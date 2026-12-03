import { describe, it, expect } from 'vitest';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { PdfRenderer } from './PdfRenderer';
import type { PreviewDescriptor } from '../../../lib/preview/types';

const descriptor: PreviewDescriptor = {
  id: 'a.pdf',
  name: 'a.pdf',
  mime: 'application/pdf',
  kind: 'attachment',
  renderer: 'pdf',
  size: 1024,
  version: 'v1',
  caps: {
    readable: true,
    runnable: false,
  },
  available_actions: [],
  warnings: [],
};

describe('PdfRenderer', () => {
  it('加载中也要挂载 canvas,否则绘制阶段取不到 ref', () => {
    const html = renderToStaticMarkup(
      createElement(PdfRenderer, {
        content: { kind: 'dataUrl', dataUrl: 'data:application/pdf;base64,AAAA' },
        descriptor,
      }),
    );
    expect(html).toContain('PDF 加载中');
    expect(html).toContain('<canvas');
  });

  it('非 dataUrl 内容不渲染任何节点', () => {
    const html = renderToStaticMarkup(
      createElement(PdfRenderer, {
        content: { kind: 'text', text: 'not pdf', truncated: false },
        descriptor,
      }),
    );
    expect(html).toBe('');
  });
});
