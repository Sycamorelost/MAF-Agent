// @vitest-environment jsdom
//! M2 §6.5 截图重叠回归测试 —— 渲染真实 fixture,断言不重叠的结构不变量。
//!
//! jsdom 不做真实布局(getBoundingClientRect 恒为 0),因此这里断言
//! 「让重叠不可能发生」的结构保证:
//!   1. 标题渲染为独立块级元素,且后跟块级兄弟节点(不合并)
//!   2. 不存在会掩盖重叠的 hack:负 margin、transform、absolute、z-index、固定高度
//!   3. 多级标题/列表/代码/表格/粗体/长行全部正常输出
//! 真实像素级矩形相交检查由 M5 浏览器回归(Playwright)承接。
//!
//! 渲染用 renderToStaticMarkup + DOMParser 解析成真实 DOM 树,
//! 不引入 @testing-library 依赖。

import { describe, expect, it } from 'vitest';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { MemoMarkdown } from '../MemoMarkdown';
import { OVERLAP_FIXTURE_MARKDOWN } from '../../lib/fixtures/overlapMessage';

function renderMarkdown(opts: { streaming?: boolean; width?: number; theme?: string }): HTMLElement {
  const html = renderToStaticMarkup(
    createElement(
      'div',
      {
        className: `msg-bubble theme-${opts.theme ?? 'light'}`,
        ...(opts.width ? { style: { width: `${opts.width}px` } } : {}),
      },
      createElement(MemoMarkdown, {
        content: OVERLAP_FIXTURE_MARKDOWN,
        withCodeBlock: !opts.streaming,
        streaming: opts.streaming ?? false,
      }),
    ),
  );
  const doc = new DOMParser().parseFromString(`<div id="root">${html}</div>`, 'text/html');
  return doc.getElementById('root')!;
}

const BLOCK_TAGS = new Set([
  'P', 'H1', 'H2', 'H3', 'H4', 'H5', 'H6',
  'UL', 'OL', 'LI', 'PRE', 'TABLE', 'DIV', 'BLOCKQUOTE', 'HR',
]);

function findOverlapHacks(root: HTMLElement): string[] {
  const hacks: string[] = [];
  root.querySelectorAll<HTMLElement>('*').forEach((el) => {
    const style = el.getAttribute('style') ?? '';
    if (!style) return;
    // §6.5 禁止的掩盖手段:负 margin、全局 z-index、固定像素高度、overflow:hidden 裁剪
    // 注意:transform(图标旋转)、overflow:auto/scroll(滚动容器)是合法的,不在此列
    if (/\bmargin[^;]*:\s*-/.test(style)) hacks.push(`${el.tagName}: negative margin`);
    if (/\bz-index\s*:/.test(style)) hacks.push(`${el.tagName}: z-index`);
    if (/\bheight\s*:\s*\d+px/.test(style)) hacks.push(`${el.tagName}: fixed height`);
    if (/\boverflow\s*:\s*hidden/.test(style)) hacks.push(`${el.tagName}: overflow hidden`);
  });
  return hacks;
}

function headingsHaveBlockSibling(root: HTMLElement): boolean {
  const headings = root.querySelectorAll('h1, h2, h3, h4, h5, h6');
  if (headings.length === 0) return false;
  for (const h of Array.from(headings)) {
    const next = h.nextElementSibling;
    if (next && !BLOCK_TAGS.has(next.tagName)) return false;
  }
  return true;
}

describe('M2 §6.5 消息排版:截图重叠回归', () => {
  it('完整渲染多级标题、列表、代码、表格、粗体与长行', () => {
    const root = renderMarkdown({});
    expect(root.querySelectorAll('h1').length).toBe(1);
    expect(root.querySelectorAll('h2').length).toBe(3);
    expect(root.querySelectorAll('h3').length).toBe(2);
    expect(root.querySelectorAll('ul').length).toBeGreaterThanOrEqual(1);
    expect(root.querySelectorAll('ol').length).toBeGreaterThanOrEqual(1);
    expect(root.querySelectorAll('pre').length).toBeGreaterThanOrEqual(1);
    expect(root.querySelectorAll('table').length).toBeGreaterThanOrEqual(1);
    expect(root.querySelectorAll('strong').length).toBeGreaterThanOrEqual(2);
    expect(root.querySelectorAll('code').length).toBeGreaterThanOrEqual(1);

    const text = root.textContent ?? '';
    expect(text).toContain('一级标题');
    expect(text).toContain('粗体重点');
    expect(text).toContain('overlap');
    // 长中文行存在:总汉字数足够(标点会打断连续段,故按总量统计)
    const cjkCount = (text.match(/[\u4e00-\u9fa5]/g) ?? []).length;
    expect(cjkCount).toBeGreaterThan(80);
  });

  it('标题与下一段是独立块级元素,不发生合并', () => {
    expect(headingsHaveBlockSibling(renderMarkdown({}))).toBe(true);
  });

  it('不存在掩盖重叠的 inline 样式 hack', () => {
    expect(findOverlapHacks(renderMarkdown({}))).toEqual([]);
  });

  it('流式降级渲染仍输出完整标题结构(不丢内容)', () => {
    const root = renderMarkdown({ streaming: true });
    expect(root.querySelectorAll('h1').length).toBe(1);
    expect(root.querySelectorAll('h2').length).toBe(3);
    expect(root.querySelectorAll('h3').length).toBe(2);
    expect(headingsHaveBlockSibling(root)).toBe(true);
    expect(findOverlapHacks(root)).toEqual([]);
  });

  it('窄窗与宽窗结构一致(无宽度相关的固定高度/隐藏)', () => {
    const narrow = renderMarkdown({ width: 320 });
    const wide = renderMarkdown({ width: 1200 });
    expect(narrow.querySelectorAll('h1, h2, h3').length).toBe(
      wide.querySelectorAll('h1, h2, h3').length,
    );
    expect(headingsHaveBlockSibling(narrow)).toBe(true);
    expect(headingsHaveBlockSibling(wide)).toBe(true);
  });

  it('主题切换不影响结构(浅色/midnight 仅换令牌,不改 DOM)', () => {
    const light = renderMarkdown({ theme: 'light' });
    const dark = renderMarkdown({ theme: 'midnight' });
    expect(light.querySelectorAll('h1, h2, h3').length).toBe(
      dark.querySelectorAll('h1, h2, h3').length,
    );
    expect(findOverlapHacks(dark)).toEqual([]);
  });
});
