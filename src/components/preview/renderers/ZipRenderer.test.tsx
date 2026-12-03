import { describe, expect, it } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { createElement } from 'react';

import { ZipRenderer } from './ZipRenderer';

const entries = [
  { path: 'README.md', size: 12, compressed: 10, is_dir: false },
  { path: 'src/', size: 0, compressed: 0, is_dir: true },
];

describe('ZipRenderer', () => {
  it('渲染条目名与大小,目录带斜杠', () => {
    const html = renderToStaticMarkup(
      createElement(ZipRenderer, { name: 'a.zip', entries, total: 2, truncated: false }),
    );
    expect(html).toContain('README.md');
    expect(html).toContain('src/');
    expect(html).toContain('1 目录');
    expect(html).toContain('1 文件');
    expect(html).not.toContain('仅显示前');
  });

  it('截断时提示总数,不静默丢弃', () => {
    const html = renderToStaticMarkup(
      createElement(ZipRenderer, { name: 'big.zip', entries, total: 900, truncated: true }),
    );
    expect(html).toContain('共 900 项');
    expect(html).toContain('仅显示前 2 项');
  });
});
