//! 数据块(```chart / ```echarts)审计:结构完整性与「图 n」正文数字一致性。
//!
//! 只做机械比对:JSON 能否解析、标题/轴标签/图例是否齐全、正文引用的数字能否在
//! 对应数据块里找到同值;同精度但相对偏差 < 5% 视为抄写错误直接阻断。

import type { DocIssue, DocIssueLevel } from './docAudit';

/** 一个数据块(```chart / ```echarts)解析出的结构事实。 */
interface ChartBlock {
  /** 第几个数据块(从 1 起,对应正文「图 n」)。 */
  index: number;
  line: number;
  kind: 'chart' | 'echarts';
  title: string;
  categories: string[];
  legend: string[];
  seriesNames: string[];
  seriesLengths: number[];
  values: number[];
}

function asRecord(value: unknown): Record<string, unknown> | null {
  return value && typeof value === 'object' && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : null;
}

function labelList(value: unknown): string[] {
  if (!Array.isArray(value)) return [];
  return value
    .map((v) => (typeof v === 'string' ? v.trim() : typeof v === 'number' ? String(v) : ''))
    .filter(Boolean);
}

function numberList(value: unknown): number[] {
  if (!Array.isArray(value)) return [];
  const out: number[] = [];
  for (const item of value) {
    const n = typeof item === 'number' ? item : typeof item === 'string' ? Number(item) : Number.NaN;
    if (Number.isFinite(n)) out.push(n);
  }
  return out;
}

function toChartBlock(raw: unknown, kind: 'chart' | 'echarts', index: number, line: number): ChartBlock {
  const data = asRecord(raw) ?? {};
  const title =
    typeof data.title === 'string' ? data.title.trim() : (asRecord(data.title)?.text as string) || '';
  const seriesRaw = Array.isArray(data.series) ? data.series : [];
  const series = seriesRaw.map(asRecord).filter((s): s is Record<string, unknown> => s !== null);
  const axis = Array.isArray(data.xAxis) ? data.xAxis[0] : data.xAxis;
  const categories = kind === 'chart' ? labelList(data.categories) : labelList(asRecord(axis)?.data);
  const values: number[] = [];
  for (const s of series) {
    values.push(...numberList(s.values ?? s.data));
  }
  return {
    index,
    line,
    kind,
    title: typeof title === 'string' ? title : '',
    categories,
    legend: labelList(asRecord(data.legend)?.data),
    seriesNames: series.map((s) => (typeof s.name === 'string' ? s.name.trim() : '')),
    seriesLengths: series.map((s) => {
      const raw2 = Array.isArray(s.values) ? s.values : Array.isArray(s.data) ? s.data : [];
      return raw2.length;
    }),
    values,
  };
}

/** 扫描 ```chart / ```echarts 围栏,解析 JSON;解析失败本身就是阻断项。 */
function parseChartBlocks(text: string): { blocks: ChartBlock[]; issues: DocIssue[] } {
  const lines = text.split(/\r?\n/);
  const blocks: ChartBlock[] = [];
  const issues: DocIssue[] = [];
  for (let i = 0; i < lines.length; i += 1) {
    const fence = lines[i].match(/^```\s*(chart|echarts)\s*$/i);
    if (!fence) continue;
    const kind = fence[1].toLowerCase() as 'chart' | 'echarts';
    let end = i + 1;
    while (end < lines.length && !/^```\s*$/.test(lines[end])) end += 1;
    const body = lines.slice(i + 1, end).join('\n');
    const index = blocks.length + 1;
    let parsed: unknown;
    try {
      parsed = JSON.parse(body);
    } catch {
      issues.push({
        kind: 'chart',
        level: 'error',
        message: `第 ${index} 个 ${kind} 数据块不是合法 JSON`,
        line: i + 1,
      });
      i = end;
      continue;
    }
    blocks.push(toChartBlock(parsed, kind, index, i + 1));
    i = end;
  }
  return { blocks, issues };
}

/** 数据块自身的完整性:标题、类目/轴标签、系列与图例数量。 */
function chartStructureIssues(block: ChartBlock): DocIssue[] {
  const issues: DocIssue[] = [];
  const tag = `图 ${block.index}(${block.kind} 数据块)`;
  const at = (message: string, level: DocIssueLevel): DocIssue => ({
    kind: 'chart',
    level,
    message: `${tag} ${message}`,
    line: block.line,
  });
  if (!block.title) issues.push(at('缺少 title', 'error'));
  if (block.categories.length === 0) {
    issues.push(at('缺少类目/轴标签(categories 或 xAxis.data)', 'error'));
  }
  if (block.seriesNames.length === 0) {
    issues.push(at('没有数据系列(series)', 'error'));
    return issues;
  }
  const unnamed = block.seriesNames.filter((n) => !n).length;
  if (unnamed > 0) issues.push(at(`有 ${unnamed} 个系列缺少 name,图例会缺项`, 'warn'));
  const mismatched = block.seriesLengths.filter(
    (len) => block.categories.length > 0 && len !== block.categories.length,
  );
  if (mismatched.length > 0) {
    issues.push(at(`系列点数 ${mismatched.join('/')} 与类目数 ${block.categories.length} 不一致`, 'error'));
  }
  if (block.legend.length > 0 && block.legend.length !== block.seriesNames.length) {
    issues.push(
      at(
        `legend.data 有 ${block.legend.length} 项,series 有 ${block.seriesNames.length} 个,图例与系列数不符`,
        'error',
      ),
    );
  }
  return issues;
}

const NUMBER_RE = /-?\d+(?:\.\d+)?/g;

function decimalsOf(token: string): number {
  const dot = token.indexOf('.');
  return dot < 0 ? 0 : token.length - dot - 1;
}

/** 取「图 n」所在的整句(到换行/句号/分号为止)。 */
function sentenceAround(text: string, at: number, len: number): { start: number; end: number } {
  const marks = ['\n', '。', '；', ';'];
  let start = 0;
  for (const mark of marks) start = Math.max(start, text.lastIndexOf(mark, at - 1) + 1);
  let end = text.length;
  for (const mark of marks) {
    const hit = text.indexOf(mark, at + len);
    if (hit >= 0) end = Math.min(end, hit);
  }
  return { start, end };
}

/** 正文「图 n」引用句里的数字必须能在第 n 个数据块里找到同值数据。 */
function chartTextIssues(text: string, blocks: ChartBlock[]): DocIssue[] {
  const issues: DocIssue[] = [];
  if (blocks.length === 0) return issues;
  for (const ref of text.matchAll(/图\s*(\d+)/g)) {
    const n = Number(ref[1]);
    const block = blocks[n - 1];
    if (!block || block.values.length === 0) continue;
    const at = ref.index ?? 0;
    const { start, end } = sentenceAround(text, at, ref[0].length);
    const sentence = text.slice(start, end);
    const skipFrom = at - start;
    const skipTo = skipFrom + ref[0].length;
    for (const token of sentence.matchAll(NUMBER_RE)) {
      const pos = token.index ?? 0;
      if (pos >= skipFrom && pos < skipTo) continue;
      const value = Number(token[0]);
      if (!Number.isFinite(value)) continue;
      if (block.values.some((v) => Math.abs(v - value) <= 1e-9)) continue;
      const digits = decimalsOf(token[0]);
      const near = block.values.find(
        (v) => decimalsOf(String(v)) === digits && v !== 0 && Math.abs(v - value) / Math.abs(v) < 0.05,
      );
      if (near === undefined) continue;
      const percent = ((Math.abs(near - value) / Math.abs(near)) * 100).toFixed(1);
      issues.push({
        kind: 'chart',
        level: 'error',
        message: `图 ${n} 的正文数字 ${token[0]} 与图中数据 ${near} 不一致(相对偏差 ${percent}%),疑似抄写错误`,
        line: text.slice(0, at).split(/\r?\n/).length,
      });
    }
  }
  return issues;
}

/** 数据块与正文数字的一致性总入口:解析失败、结构缺项、数字对不上都在这里报。 */
export function chartIssues(text: string): DocIssue[] {
  const { blocks, issues } = parseChartBlocks(text);
  return [...issues, ...blocks.flatMap(chartStructureIssues), ...chartTextIssues(text, blocks)];
}
