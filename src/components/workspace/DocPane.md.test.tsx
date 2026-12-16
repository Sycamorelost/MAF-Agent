// @vitest-environment jsdom
//! DocPane × Markdown 渲染:预览模式必须把 Markdown 真的渲染成 DOM,
//! 而不是把源码原样贴进面板(表格 / 代码块 / 公式 / 图表容器都要挂载)。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from 'vitest';

import { DocPane } from './DocPane';
import { fsOpen, fsWriteText } from '../../lib/ipc/fs';
import { docReadText } from '../../lib/ipc/window';

vi.mock('../../lib/ipc/window', () => ({ docReadText: vi.fn() }));

vi.mock('../../lib/ipc/fs', () => ({ fsOpen: vi.fn(), fsWriteText: vi.fn() }));

/** 包含 h1 / 表格 / 代码块 / 行内与块级公式 / mermaid 的最小样张。 */
const SAMPLE = [
  '# 预览渲染断言',
  '',
  '行内公式 $E = mc^2$,LaTeX 定界符 \\(a^2 + b^2 = c^2\\)。',
  '',
  '| 左对齐 | 居中 | 右对齐 |',
  '|:---|:---:|---:|',
  '| 文件名 | 渲染器 | 字节数 |',
  '| `report.md` | markdown | 2048 |',
  '',
  '$$',
  '\\int_0^1 x^2 \\, dx = \\frac{1}{3}',
  '$$',
  '',
  '```ts',
  'export const add = (a: number, b: number): number => a + b;',
  '```',
  '',
  '```mermaid',
  'graph TD',
  '  A[开始] --> B{判断}',
  '  B -->|是| C[结束]',
  '```',
  '',
].join('\n');

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let container: HTMLDivElement;
let root: Root;

async function flush(rounds = 4) {
  for (let i = 0; i < rounds; i++) {
    await act(async () => {
      await Promise.resolve();
    });
  }
}

async function mount() {
  await act(async () => {
    root.render(<DocPane path="D:/x/showcase.md" name="showcase.md" sessionId={null} />);
    await Promise.resolve();
  });
  await flush();
}

beforeEach(() => {
  vi.clearAllMocks();
  (docReadText as Mock).mockResolvedValue({ text: SAMPLE, bytes: SAMPLE.length });
  (fsWriteText as Mock).mockResolvedValue({
    rel: 'showcase.md',
    bytes: SAMPLE.length,
    backup_id: null,
  });
  (fsOpen as Mock).mockResolvedValue(undefined);
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

describe('DocPane Markdown 预览', () => {
  // 全量套件并发时,mermaid 懒加载 + KaTeX 首次渲染可能超过默认 5s;显式放宽而不是 skip
  it('标题 / 表格 / 代码块 / 公式都渲染成真实 DOM', async () => {
    await mount();

    expect(docReadText).toHaveBeenCalledWith('D:/x/showcase.md', null);
    // 读取完成后不再是加载态
    expect(container.querySelector('.docw-loading')).toBeNull();
    // md 走 MarkdownRenderer 容器
    expect(container.querySelector('.pv-markdown')).not.toBeNull();

    expect(container.querySelector('h1')?.textContent).toContain('预览渲染断言');
    expect(container.querySelector('table')).not.toBeNull();
    expect(container.querySelector('.md-table-wrap table')).not.toBeNull();

    // 代码块:pre>code 真的存在,并被 CodeBlock 容器包裹
    expect(container.querySelector('pre code')).not.toBeNull();
    expect(container.querySelector('.codeblock pre code')).not.toBeNull();
    expect(container.querySelector('.codeblock')).not.toBeNull();

    // 公式:行内与块级都交给 KaTeX 渲染
    const katex = container.querySelectorAll('.katex');
    expect(katex.length).toBeGreaterThan(0);
    expect(container.querySelector('.katex-display')).not.toBeNull();
  }, 20000);

  it('面板文本里不残留 $$ 与 \\( 这类裸露定界符', async () => {
    await mount();

    const text = container.textContent ?? '';
    expect(text).not.toContain('$$');
    expect(text).not.toContain('\\(');
    // 围栏也没被原样输出
    expect(text).not.toContain('```');
    expect(text).not.toContain('|:---|');
  }, 20000);

  it('mermaid 走图表容器分流,不落成普通代码块', async () => {
    await mount();

    const block = container.querySelector('.mermaid-block');
    expect(block).not.toBeNull();
    // 懒加载 / jsdom 环境不一定能画出 SVG:要么出图,要么给出可读的加载/降级文案
    expect(block!.querySelector('svg, .mermaid-loading, .mermaid-error')).not.toBeNull();
    // mermaid 源码不能退回成 CodeBlock 的深色代码块
    expect(container.querySelectorAll('.codeblock').length).toBe(1);
  }, 20000);
});
