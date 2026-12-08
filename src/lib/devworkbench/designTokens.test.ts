//! C2 静态 token 校验的冻结测试:token 写法不报,硬编码才报,微调尺寸豁免。

import { describe, expect, it } from 'vitest';
import { scanCssTokens, summarizeTokens } from './designTokens';

const css = `:root { --brand: #123456; }
.card { color: #fff; font-size: 13px; padding: 12px; border-radius: 6px; }
.ok { color: var(--text-1); font-size: var(--font-micro); padding: 1px 2px; border-radius: var(--radius-s); }
/* color: #000; 注释不报 */
.edge { border: 1px solid var(--border); gap: 3px; }`;

describe('scanCssTokens', () => {
  it('只报告硬编码的颜色/字号/间距/圆角', () => {
    const hits = scanCssTokens('a.css', css);
    expect(hits.map((h) => h.kind).sort()).toEqual(['color', 'font-size', 'radius', 'spacing']);
    expect(hits.find((h) => h.kind === 'color')?.value).toBe('#fff');
    expect(hits.every((h) => h.line !== 3)).toBe(true);
  });

  it('1px/2px/3px 的描边与微调不报', () => {
    const hits = scanCssTokens('b.css', '.x { border: 1px solid #ccc; gap: 3px; }');
    expect(hits.map((h) => h.kind)).toEqual(['color']);
  });

  it('汇总按类别计数', () => {
    const s = summarizeTokens(scanCssTokens('a.css', css));
    expect(s.total).toBe(4);
    expect(s.color).toBe(1);
    expect(s['font-size']).toBe(1);
  });
});
