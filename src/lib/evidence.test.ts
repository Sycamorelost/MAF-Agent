//! R3 证据与引用的冻结测试。

import { describe, expect, it } from 'vitest';
import { citationReport, evidenceLines, newEvidence } from './evidence';

describe('citationReport', () => {
  const entries = [
    newEvidence('结论 A', '来源 A', 'https://a'),
    newEvidence('结论 B', '来源 B'),
  ];

  it('全部引用且编号有效时通过', () => {
    const r = citationReport('论点 [1] 与 [2]', entries);
    expect(r.ok).toBe(true);
    expect(r.uncited).toEqual([]);
  });

  it('引用不存在的编号与未引用条目都要报告', () => {
    const r = citationReport('只有 [3]', entries);
    expect(r.ok).toBe(false);
    expect(r.unresolved).toEqual([3]);
    expect(r.uncited).toEqual([1, 2]);
  });

  it('没有证据时不能算引用完整', () => {
    expect(citationReport('正文 [1]', []).ok).toBe(false);
  });

  it('导出证据表带编号与链接', () => {
    expect(evidenceLines(entries)[0]).toContain('[1] 结论 A — 来源 A https://a');
  });
});
