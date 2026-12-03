import { describe, expect, it } from 'vitest';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { buildDescriptor } from '../../../lib/preview/descriptor';
import { MetaRenderer } from './MetaRenderer';

const target = {
  source: 'attachment' as const,
  asset_id: 'a1',
  display_name: 'archive.7z',
  requested_mode: 'auto' as const,
};

describe('MetaRenderer 降级页', () => {
  it('7z 走 meta 并说明仅展示元信息', () => {
    const { descriptor, reason } = buildDescriptor(target, {
      size: 1536,
      mime: 'application/x-7z-compressed',
      mtimeMs: 1,
    });
    expect(descriptor.renderer).toBe('meta');
    const html = renderToStaticMarkup(createElement(MetaRenderer, { descriptor, reason }));
    expect(html).toContain('archive.7z');
    expect(html).toContain('未知格式');
    expect(html).toContain('1.5 KB');
  });

  it('旧版 .doc 提示转存为 docx', () => {
    const { descriptor } = buildDescriptor(
      { ...target, display_name: 'legacy.doc' },
      { size: 56 * 1024, mime: 'application/msword', mtimeMs: 1 },
    );
    expect(descriptor.renderer).toBe('meta');
    const html = renderToStaticMarkup(
      createElement(MetaRenderer, { descriptor, reason: '旧版二进制格式' }),
    );
    expect(html).toContain('旧版二进制 Office 格式暂不支持,请转存为 docx/pptx/xlsx 或外部打开');
    expect(html).toContain('56 KB');
  });
});
