//! R4 产物验收 —— 对报告类产物做结构检查:标题层级、图/表/公式编号、符号表、引用完整。
//!
//! 只做静态规则,不假装"读懂了内容":
//! - 标题从 # 开始、不跳级
//! - 图/表/公式编号从 1 连续递增
//! - 符号说明小节必须含表格,且表中符号在正文出现
//! - 有证据表时,正文引用 [n] 必须落在证据范围内
//!
//! S1-4 起,结构缺陷按 `error` 返回(阻断项),措辞类提示仍为 `warn`。
//! S1-6 起增加两项硬校验:数据块与正文数字一致、公式引用与定义双向对应。

import { chartIssues } from './docChartAudit';
import type { EvidenceEntry } from '../evidence';

export type DocIssueKind =
  | 'heading'
  | 'figure'
  | 'table'
  | 'formula'
  | 'symbol'
  | 'citation'
  | 'chart'
  | 'stat'
  | 'evidence'
  | 'empty';

export type DocIssueLevel = 'error' | 'warn';

export interface DocIssue {
  kind: DocIssueKind;
  /** error = 阻断项,必须修复;warn = 提示。 */
  level: DocIssueLevel;
  message: string;
  line?: number;
}

function headingIssues(text: string): DocIssue[] {
  const issues: DocIssue[] = [];
  let prev = 0;
  text.split(/\r?\n/).forEach((raw, i) => {
    const m = raw.match(/^(#{1,6})\s+\S/);
    if (!m) return;
    const level = m[1].length;
    if (prev === 0 && level !== 1) {
      issues.push({
        kind: 'heading',
        level: 'error',
        message: '首个标题应为一级标题(#)',
        line: i + 1,
      });
    } else if (prev > 0 && level > prev + 1) {
      issues.push({
        kind: 'heading',
        level: 'error',
        message: `标题层级跳级:H${prev} 直接到 H${level}`,
        line: i + 1,
      });
    }
    prev = level;
  });
  return issues;
}

interface Numbered {
  n: number;
  label: string;
  line: number;
}

/** 收集编号并按首次出现顺序校验连续性(重复引用不重复计数)。 */
function sequenceIssues(kind: 'figure' | 'table' | 'formula', label: string, nums: Numbered[]): DocIssue[] {
  const issues: DocIssue[] = [];
  const seen = new Set<number>();
  for (const { n, label: hit, line } of nums) {
    if (seen.has(n)) continue;
    seen.add(n);
    const expected = seen.size;
    if (n !== expected) {
      issues.push({
        kind,
        level: 'error',
        message: `${label}编号不连续:期望 ${expected},实际 ${hit}`,
        line,
      });
    }
  }
  return issues;
}

function collect(text: string, pattern: RegExp): Numbered[] {
  const out: Numbered[] = [];
  for (const m of text.matchAll(pattern)) {
    const raw = m[1] ?? m[2];
    if (!raw) continue;
    const line = text.slice(0, m.index ?? 0).split(/\r?\n/).length;
    out.push({ n: Number(raw), label: m[0], line });
  }
  return out;
}

function figureIssues(text: string): DocIssue[] {
  return sequenceIssues('figure', '图表', collect(text, /(?:图|Figure|Fig\.?)\s*(\d+)/gi));
}

function tableIssues(text: string): DocIssue[] {
  return sequenceIssues('table', '表格', collect(text, /表\s*(\d+)|\bTable\s*(\d+)/gi));
}

function formulaIssues(text: string): DocIssue[] {
  const nums = collect(text, /(?:式|公式)\s*[(（]\s*(\d+)\s*[)）]|\\tag\{(\d+)\}/g);
  return sequenceIssues('formula', '公式', nums);
}

/** 符号说明小节:必须有表格,表内符号要在正文其他位置出现。 */
function symbolIssues(text: string): DocIssue[] {
  const head = text.match(/^#{1,6}\s*[^\n]*符号(?:说明|表)[^\n]*$/m);
  if (!head || head.index === undefined) return [];
  const start = head.index + head[0].length;
  const rest = text.slice(start);
  const next = rest.search(/^#{1,6}\s/m);
  const section = next >= 0 ? rest.slice(0, next) : rest;
  const rows = section
    .split(/\r?\n/)
    .filter((l) => /^\s*\|/.test(l))
    .filter((l) => !/^\s*\|?[\s:|-]+\|?\s*$/.test(l));
  if (rows.length <= 1) {
    return [{ kind: 'symbol', level: 'error', message: '符号说明缺少表格(至少一行符号定义)' }];
  }
  const symbols = rows
    .slice(1)
    .map(
      (row) =>
        row
          .split('|')
          .map((s) => s.trim())
          .filter(Boolean)[0] ?? '',
    )
    .map((s) => s.replace(/[`*_$]/g, '').trim())
    .filter(Boolean);
  const outside = text.slice(0, head.index) + text.slice(start + section.length);
  const missing = symbols.filter((s) => !outside.includes(s));
  if (missing.length === 0) return [];
  return [
    {
      kind: 'symbol',
      level: 'error',
      message: `符号未在正文使用:${missing.slice(0, 5).join('、')}`,
    },
  ];
}

function citationIssues(text: string, entries: EvidenceEntry[]): DocIssue[] {
  const citationCount = entries.length;
  if (citationCount <= 0) return [];
  const cited = new Set<number>();
  for (const m of text.matchAll(/\[(\d+)\]/g)) cited.add(Number(m[1]));
  const issues: DocIssue[] = [];
  for (const n of [...cited].sort((a, b) => a - b)) {
    if (n < 1 || n > citationCount) {
      issues.push({
        kind: 'citation',
        level: 'error',
        message: `引用了不存在的证据 [${n}](证据表 ${citationCount} 条)`,
      });
    }
  }
  if (cited.size === 0) {
    issues.push({ kind: 'citation', level: 'warn', message: '正文没有引用证据(缺少 [n] 标注)' });
  }
  return issues;
}

/** 硬阻断:正文引用 [n],但该证据条目 verified=false(未通过 paper_search verify 核验)。 */
function evidenceVerifyIssues(text: string, entries: EvidenceEntry[]): DocIssue[] {
  if (entries.length === 0) return [];
  const cited = new Set<number>();
  for (const m of text.matchAll(/\[(\d+)\]/g)) cited.add(Number(m[1]));
  const issues: DocIssue[] = [];
  for (const n of [...cited].sort((a, b) => a - b)) {
    if (n < 1 || n > entries.length) continue; // citationIssues 已拦
    const entry = entries[n - 1];
    if (!entry.verified) {
      issues.push({
        kind: 'evidence',
        level: 'error',
        message: `证据 [${n}]("${entry.claim.slice(0, 40)}") 未核验,却在正文中被当成事实引用;必须先调 paper_search verify 通过,或在正文标注"[未核验]"`,
      });
    }
  }
  return issues;
}

/** 公式引用与定义双向校验:引用了 n 却没有第 n 个定义即阻断。 */
function formulaReferenceIssues(text: string): DocIssue[] {
  const defs = new Set<number>();
  for (const m of text.matchAll(/\\tag\{(\d+)\}/g)) defs.add(Number(m[1]));
  for (const line of text.split(/\r?\n/)) {
    if (!line.includes('=')) continue;
    const tail = line.match(/[(（]\s*(\d+)\s*[)）]\s*$/);
    if (tail) defs.add(Number(tail[1]));
  }
  // 全文没有任何可识别的公式定义时,无法区分「编号公式」与「普通序号」,不猜。
  if (defs.size === 0) return [];
  const refs = new Set<number>();
  for (const m of text.matchAll(/(?:式|公式)\s*[(（]\s*(\d+)\s*[)）]/g)) refs.add(Number(m[1]));
  const issues: DocIssue[] = [];
  for (const n of [...refs].sort((a, b) => a - b)) {
    if (defs.has(n)) continue;
    issues.push({
      kind: 'formula',
      level: 'error',
      message: `引用了式(${n}),但正文没有该公式的定义(\\tag{${n}} 或公式行尾编号)`,
    });
  }
  for (const n of [...defs].sort((a, b) => a - b)) {
    if (refs.has(n)) continue;
    issues.push({ kind: 'formula', level: 'warn', message: `式(${n}) 已定义但正文从未引用` });
  }
  return issues;
}

/** 审计正文;evidence 为证据表(空数组表示不检查引用/核验)。 */
export function auditDocument(text: string, evidence: EvidenceEntry[] = []): DocIssue[] {
  if (!text.trim()) return [{ kind: 'empty', level: 'error', message: '正文为空' }];
  return [
    ...headingIssues(text),
    ...figureIssues(text),
    ...tableIssues(text),
    ...formulaIssues(text),
    ...formulaReferenceIssues(text),
    ...symbolIssues(text),
    ...citationIssues(text, evidence),
    ...evidenceVerifyIssues(text, evidence),
    ...chartIssues(text),
    ...statIssues(text),
  ];
}

/** 统计报告必备字段:样本量 n=、效应量、置信区间。命中任意统计检验关键字时至少要有其中 2 项。 */
function statIssues(text: string): DocIssue[] {
  const issues: DocIssue[] = [];
  const statMarkers = [
    /t[ 检验]/,
    /卡方/,
    /chi[- ]?square/i,
    /ANOVA/i,
    /方差分析/,
    /回归/,
    /regression/i,
    /相关分析|correlation/i,
    /p[ ＜<≤=]/,
    /效应量/,
    /置信区间/,
    /样本量/,
    /显著性水平/,
  ];
  const hasStatTest = statMarkers.some((re) => re.test(text));
  if (!hasStatTest) return issues;
  const checks = [
    /样本量[=:： \u3000]*\d+/,
    /n[=:： \u3000]*\d+/,
    /效应量/,
    /[dzrf]\s*=\s*-?\d/,
    /95%CI|95 可信区间|置信区间|CI\s*\[.+, .+\]/,
  ];
  const hit = checks.filter((re) => re.test(text)).length;
  if (hit < 2) {
    issues.push({
      kind: 'stat',
      level: 'warn',
      message: `识别到统计检验但必备字段不足:已命中 ${hit} 项,建议补充样本量(n)、效应量(d/r/z/f)、置信区间(95%CI) 中的至少 2 项`,
    });
  }
  return issues;
}

/** 阻断项:必须修复后才能交付。 */
export function blockingIssues(issues: DocIssue[]): DocIssue[] {
  return issues.filter((i) => i.level === 'error');
}
