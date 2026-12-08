//! R3 证据表与强制引用 —— 论点必须能落到来源。
//!
//! `citationReport` 只做机械核对:正文 [n] 是否都能在证据表里找到,
//! 以及证据表里哪些条目从未被引用。它不评价观点是否正确。

export interface EvidenceEntry {
  id: string;
  /** 论点/结论 */
  claim: string;
  /** 来源(标题、作者、机构等) */
  source: string;
  /** 链接或本地路径 */
  url: string;
  note: string;
  /** 是否已通过 paper_search verify 核验(默认 false) */
  verified: boolean;
}

let seq = 0;

export function newEvidence(claim: string, source: string, url = ''): EvidenceEntry {
  seq += 1;
  return {
    id: `e-${Date.now().toString(36)}-${seq}`,
    claim: claim.trim(),
    source: source.trim() || '未标注来源',
    url: url.trim(),
    note: '',
    verified: false,
  };
}

export function updateEvidence(
  list: EvidenceEntry[],
  id: string,
  patch: Partial<Pick<EvidenceEntry, 'claim' | 'source' | 'url' | 'note'>>,
): EvidenceEntry[] {
  return list.map((e) => (e.id === id ? { ...e, ...patch } : e));
}

export interface CitationReport {
  /** 正文出现的引用编号(去重升序) */
  cited: number[];
  /** 证据表中不存在的编号 */
  unresolved: number[];
  /** 证据表中从未被引用的条目序号(从 1 开始) */
  uncited: number[];
  ok: boolean;
}

/** 核对正文引用;证据表为空时直接返回 ok=false(没有证据就谈不上引用完整)。 */
export function citationReport(text: string, entries: EvidenceEntry[]): CitationReport {
  const cited = new Set<number>();
  for (const m of text.matchAll(/\[(\d+)\]/g)) cited.add(Number(m[1]));
  const citedList = [...cited].sort((a, b) => a - b);
  const total = entries.length;
  const unresolved = citedList.filter((n) => n < 1 || n > total);
  const uncited: number[] = [];
  for (let i = 1; i <= total; i++) if (!cited.has(i)) uncited.push(i);
  return {
    cited: citedList,
    unresolved,
    uncited,
    ok: total > 0 && unresolved.length === 0 && citedList.length > 0,
  };
}

/** 证据表 → 注入/导出用的编号列表。 */
export function evidenceLines(entries: EvidenceEntry[]): string[] {
  return entries.map((e, i) => {
    const link = e.url ? ` ${e.url}` : '';
    return `[${i + 1}] ${e.claim} — ${e.source}${link}`;
  });
}
