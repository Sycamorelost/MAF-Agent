import { describe, expect, it, vi } from 'vitest';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { Chip } from './Chip';

describe('ui/Chip', () => {
  it('无 onClick 时渲染为 span，类名固定为 chip', () => {
    const html = renderToStaticMarkup(createElement(Chip, null, '2024'));
    expect(html).toBe('<span class="chip">2024</span>');
  });

  it('有 onClick 时渲染为 button，active 追加 on', () => {
    const html = renderToStaticMarkup(
      createElement(Chip, { onClick: () => {}, active: true, children: '已选中' }),
    );
    expect(html).toContain('<button');
    expect(html).toContain('chip on');
  });

  it('点击回调可触发', () => {
    const onClick = vi.fn();
    const el = Chip({ children: 'x', onClick });
    expect(el.props.onClick).toBe(onClick);
  });
});
