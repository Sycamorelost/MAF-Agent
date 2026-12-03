import fc from 'fast-check';
import { describe, expect, it } from 'vitest';
import type { SourceItem } from '../../lib/ipc/websearch';
import {
  MAX_FRAGMENT,
  MAX_SOURCES,
  buildEvidenceBlock,
  domainOf,
  formatFetchedAt,
  mergeSources,
  normalizeUrl,
} from './searchEvidence';

function item(id: number, url: string, extra: Partial<SourceItem> = {}): SourceItem {
  return {
    id,
    title: `来源${id}`,
    url,
    snippet: `摘要${id}`,
    engine: 'bocha',
    published: null,
    ...extra,
  };
}

describe('mergeSources(P0-2 跨检索式合并)', () => {
  it('规范化 URL 去重后重新连续编号', () => {
    const merged = mergeSources([
      [item(1, 'https://a.com/x/'), item(2, 'https://a.com/x#top')],
      [item(1, 'https://b.com/y')],
    ]);
    expect(merged.map((s) => s.id)).toEqual([1, 2]);
    expect(merged[1].url).toBe('https://b.com/y');
  });

  it('同域最多 2 条,总量不超过上限', () => {
    const sameHost = Array.from({ length: 5 }, (_, i) => item(i + 1, `https://same.com/${i}`));
    expect(mergeSources([sameHost])).toHaveLength(2);
    const many = Array.from({ length: 10 }, (_, i) => item(i + 1, `https://s${i}.com/p`));
    expect(mergeSources([many])).toHaveLength(MAX_SOURCES);
  });

  it('域名与跟踪参数归一', () => {
    expect(domainOf('https://www.Example.com:8443/a')).toBe('example.com');
    expect(normalizeUrl('https://e.com/a/?utm_source=x&id=7#s')).toBe('https://e.com/a?id=7');
  });
});

describe('buildEvidenceBlock(P0-3 证据分级注入)', () => {
  it('输出标题/域名/日期/证据类型、完整 URL 与片段', () => {
    const block = buildEvidenceBlock([
      item(1, 'https://example.edu.cn/p', {
        title: '预编码定义',
        summary: '预编码是在发送端……',
        evidence: '原理',
        published: '2024-05-01T08:00:00Z',
      }),
    ]);
    expect(block).toContain('【联网证据 · 共 1 条');
    expect(block).toContain('[1] 预编码定义 | example.edu.cn | 2024-05-01 | 证据类型：原理');
    expect(block).toContain('URL：https://example.edu.cn/p');
    expect(block).toContain('片段：预编码是在发送端……');
  });

  it('检索时间与「优先 web_fetch、每轮最多补检 2 次」规则随证据注入', () => {
    const block = buildEvidenceBlock(
      [item(1, 'https://a.com/x')],
      new Date(2026, 11, 2, 9, 5),
    );
    expect(block).toContain('检索于 2026-12-02 09:05');
    expect(block).toContain('web_fetch');
    expect(block).toContain('最多补检 2 次');
    expect(formatFetchedAt(new Date(2026, 0, 3, 8, 7))).toBe('2026-01-03 08:07');
  });

  it('携带答案页规则、冲突规则与单一来源标注要求', () => {
    const block = buildEvidenceBlock([item(1, 'https://a.com/x')]);
    expect(block).toContain('结论」级来源');
    expect(block).toContain('只能作为待验证线索');
    expect(block).toContain('多源冲突');
    expect(block).toContain('单一来源');
    expect(block).toContain('来源不足');
  });

  it('片段超长时截断,空摘要给出占位', () => {
    const long = buildEvidenceBlock([
      item(1, 'https://a.com/x', { snippet: '甲'.repeat(MAX_FRAGMENT + 50) }),
    ]);
    expect(long).toContain('…');
    const empty = buildEvidenceBlock([item(1, 'https://a.com/x', { snippet: '' })]);
    expect(empty).toContain('（无摘要）');
  });

  it('无证据时不生成块', () => {
    expect(buildEvidenceBlock([])).toBe('');
  });
});

describe('searchEvidence 属性测试(P1-2)', () => {
  it('回归:空查询分隔符前的空白不会破坏幂等性', () => {
    const normalized = normalizeUrl('HTTPS://Example.COM/ ?');
    expect(normalized).toBe('https://example.com');
    expect(normalizeUrl(normalized)).toBe(normalized);
  });

  it('任意 URL:规范化幂等,输出为小写且无 fragment', () => {
    fc.assert(
      fc.property(fc.string({ maxLength: 180 }), (url) => {
        const once = normalizeUrl(url);
        expect(normalizeUrl(once)).toBe(once);
        expect(once).not.toContain('#');
        expect(once).toBe(once.trim());
      }),
      { numRuns: 200 },
    );
  });

  it('任意来源集合:合并结果有界、去重、同域限流且编号连续', () => {
    const source = fc.record({
      url: fc.oneof(
        fc.webUrl(),
        fc.constantFrom('https://same.com/a', 'https://same.com/b', 'https://same.com/c'),
      ),
      title: fc.string({ maxLength: 20 }),
      snippet: fc.string({ maxLength: 40 }),
    });
    fc.assert(
      fc.property(
        fc.array(fc.array(source, { maxLength: 8 }), { maxLength: 5 }),
        fc.nat(8),
        (groups, limit) => {
          const input = groups.map((group, g) =>
            group.map((value, i) => item(g * 10 + i + 1, value.url, value)),
          );
          const merged = mergeSources(input, limit);
          expect(merged.length).toBeLessThanOrEqual(limit);
          expect(merged.map((s) => s.id)).toEqual(merged.map((_, i) => i + 1));
          expect(new Set(merged.map((s) => normalizeUrl(s.url))).size).toBe(merged.length);
          const counts = new Map<string, number>();
          for (const source of merged) {
            const host = domainOf(source.url);
            counts.set(host, (counts.get(host) ?? 0) + 1);
          }
          expect([...counts.values()].every((count) => count <= 2)).toBe(true);
        },
      ),
      { numRuns: 150 },
    );
  });
});
