import { describe, expect, it } from 'vitest';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { EmptyState } from './EmptyState';

describe('ui/EmptyState', () => {
  it('渲染标题与说明', () => {
    const html = renderToStaticMarkup(
      createElement(EmptyState, { title: '还没有文献条目', desc: '导入 BibTeX 或添加 PDF 后会出现在这里' }),
    );
    expect(html).toContain('ui-empty');
    expect(html).toContain('还没有文献条目');
    expect(html).toContain('导入 BibTeX 或添加 PDF 后会出现在这里');
  });

  it('可选操作区按需渲染', () => {
    const withAction = renderToStaticMarkup(
      createElement(EmptyState, { title: '空', action: createElement('button', null, '去导入') }),
    );
    expect(withAction).toContain('ui-empty-action');
    expect(withAction).toContain('去导入');

    const withoutAction = renderToStaticMarkup(createElement(EmptyState, { title: '空' }));
    expect(withoutAction).not.toContain('ui-empty-action');
  });
});
