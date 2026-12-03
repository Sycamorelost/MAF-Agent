// @vitest-environment jsdom
//! Office 结构化 renderer 测试 —— 只断言 DTO → DOM 的结构,不冒充版式还原。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { DocxRenderer } from './DocxRenderer';
import { XlsxRenderer } from './XlsxRenderer';
import { PptxRenderer } from './PptxRenderer';

// React 19 的 act 需要显式标记测试环境,否则每次渲染都会打 warning
(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
let host: HTMLDivElement | null = null;

function mount(node: React.ReactNode) {
  host = document.createElement('div');
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => root!.render(node));
  return host;
}

afterEach(() => {
  act(() => root?.unmount());
  host?.remove();
  root = null;
  host = null;
});

describe('DocxRenderer', () => {
  it('渲染段落与表格,并显示截断提示', () => {
    const el = mount(
      <DocxRenderer
        doc={{
          kind: 'docx',
          name: 'a.docx',
          truncated: true,
          blocks: [
            { type: 'paragraph', text: '标题行' },
            { type: 'table', rows: [['姓名', '分数'], ['张三', '95']] },
          ],
        }}
      />,
    );
    expect(el.textContent).toContain('标题行');
    expect(el.querySelectorAll('table tr')).toHaveLength(2);
    expect(el.textContent).toContain('张三');
    expect(el.textContent).toContain('已截断');
  });

  it('空文档给出明确空态', () => {
    const el = mount(
      <DocxRenderer doc={{ kind: 'docx', name: 'e.docx', blocks: [], truncated: false }} />,
    );
    expect(el.textContent).toContain('没有可读取的正文');
  });
});

describe('XlsxRenderer', () => {
  it('多工作表可切换,并显示行列规模', () => {
    const el = mount(
      <XlsxRenderer
        doc={{
          kind: 'xlsx',
          name: 'b.xlsx',
          truncated: false,
          sheets: [
            { name: '成绩', rows: [['姓名', '分数'], ['张三', '95']], total_rows: 2, total_cols: 2, truncated: false },
            { name: '说明', rows: [['备注']], total_rows: 1, total_cols: 1, truncated: false },
          ],
        }}
      />,
    );
    expect(el.textContent).toContain('2 行 × 2 列');
    expect(el.textContent).toContain('张三');
    const tabs = el.querySelectorAll<HTMLButtonElement>('.pv-sheet-tab');
    expect(tabs).toHaveLength(2);
    act(() => tabs[1].click());
    expect(el.textContent).toContain('备注');
  });
});

describe('PptxRenderer', () => {
  it('显示页码、当前页文本与备注,可翻页', () => {
    const el = mount(
      <PptxRenderer
        doc={{
          kind: 'pptx',
          name: 'c.pptx',
          truncated: false,
          slides: [
            { index: 1, texts: ['第一页标题'], notes: ['演讲备注'] },
            { index: 2, texts: ['第二页正文'], notes: [] },
          ],
        }}
      />,
    );
    expect(el.textContent).toContain('第 1 / 2 页');
    expect(el.textContent).toContain('第一页标题');
    expect(el.textContent).toContain('演讲备注');
    const buttons = el.querySelectorAll<HTMLButtonElement>('.pv-slide-btn');
    act(() => buttons[1].click());
    expect(el.textContent).toContain('第 2 / 2 页');
    expect(el.textContent).toContain('第二页正文');
  });
});
