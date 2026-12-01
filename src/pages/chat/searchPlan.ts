/**
 * 查询规划(P0-1):把「题目/问题原文」转成以概念为单位的检索式。
 *
 * 为什么需要:把「题干 + A/B/C/D 选项」整段送进搜索引擎时,最匹配的文档必然是
 * 「XX 真题及答案解析」。先剥离选项行与「答案/下列/选出」等标记,再按概念生成
 * 子查询,召回才会落在定义、原理、教程这类可核验的来源上。
 *
 * 纯规则实现(不依赖模型,可在发送链路同步执行),模型可用时再考虑替换为规划器。
 */

export interface SearchPlan {
  /** 题干中的候选概念(按关键程度排序)。 */
  concepts: string[];
  /** 从题干里抽取的限定条件(如「选出不正确项」「可能为多选」)。 */
  constraints: string[];
  /** 实际用于检索的子查询(2-4 条)。 */
  queries: string[];
}

/** 子查询上限:准备阶段并发执行,再多只会拖慢首字。 */
export const MAX_QUERIES = 4;

/** 出现即等于「搜答案」的词,不允许进入检索式。 */
const FORBIDDEN = ['答案', '选什么', '解析'];

/** 选项行:A. / A、 / （A） / (A) 开头。 */
const OPTION_LINE = /^\s*(?:[A-DＡ-Ｄa-d]\s*[.、．:：)）]|[(（]\s*[A-DＡ-Ｄa-d]\s*[)）])/;
/** 行内选项标记;出现 ≥2 次才认为选项写在同一行。 */
const INLINE_OPTION = /(?:^|[\s，,；;。：:）)])\s*[(（]?\s*[A-DＡ-Ｄ]\s*[.、．:：)）]/g;

/** 干扰检索的题目用语(先删除,避免「答案」「选出」被当成概念)。 */
const MARKERS = [
  '正确答案是',
  '正确答案',
  '参考答案',
  '标准答案',
  '答案解析',
  '答案',
  '解析',
  '下列',
  '以下',
  '本题',
  '请选择',
  '选出',
  '多选',
  '单选',
];

const PREFIX = [
  '帮我',
  '请',
  '麻烦',
  '能否',
  '可以',
  '关于',
  '对于',
  '根据',
  '已知',
  '假设',
  '采用',
  '使用',
  '利用',
  '通过',
  '什么是',
  '什么叫',
  '何为',
  '若',
  '当',
  '在',
  '则',
  '其',
  '该',
  '此',
];

const SUFFIX = [
  '是什么',
  '有哪些',
  '为什么',
  '怎么样',
  '如何',
  '的说法',
  '的描述',
  '的区别',
  '的联系',
  '的区别是什么',
  '的是',
  '会',
  '时',
  '中',
  '下',
];

/** 命中即不是概念(判断类、指代类词)。 */
const DROP = [
  '正确',
  '错误',
  '属于',
  '符合',
  '选项',
  '题目',
  '内容',
  '描述',
  '主要',
  '可能',
  '应该',
  '需要',
  '可以',
  '这份',
  '那份',
];

const EN_STOP = new Set([
  'what',
  'when',
  'where',
  'which',
  'who',
  'whom',
  'whose',
  'why',
  'how',
  'the',
  'and',
  'or',
  'of',
  'to',
  'in',
  'on',
  'for',
  'is',
  'are',
  'was',
  'were',
  'be',
  'been',
  'a',
  'an',
  'does',
  'do',
  'did',
  'with',
  'between',
  'from',
  'by',
  'as',
  'that',
  'this',
  'it',
  'its',
  'can',
  'could',
  'should',
  'would',
  'about',
  'into',
  'than',
  'then',
  'difference',
  'differences',
  'explain',
  'meaning',
  'definition',
  'compare',
  'versus',
  'vs',
  'tell',
  'please',
  'there',
]);

/** 比较类连接词:两侧通常是本题真正要辨析的一对概念。 */
const PAIR_JOIN = /^(以及|与|和|及|或)$/;

/** 去掉选项行与行内选项,只保留题干。 */
function stripOptions(text: string): string {
  const stem = text
    .split(/\r?\n/)
    .filter((line) => !OPTION_LINE.test(line))
    .join('\n');
  const inline = stem.match(INLINE_OPTION);
  if (inline && inline.length >= 2) {
    const first = stem.search(/(?:^|[\s，,；;。：:）)])\s*[(（]?\s*A\s*[.、．:：)）]/);
    if (first > 0) return stem.slice(0, first);
  }
  return stem;
}

function stripMarkers(text: string): string {
  let out = text;
  for (const m of MARKERS) out = out.split(m).join(' ');
  return out;
}

function isStopTerm(term: string): boolean {
  const lower = term.toLowerCase();
  if (EN_STOP.has(lower)) return true;
  return DROP.some((w) => term.includes(w));
}

function cleanToken(raw: string): string {
  let t = raw.trim();
  // 前缀可能叠加(如「请帮我……」),最多剥 3 层
  for (let round = 0; round < 3; round += 1) {
    const before = t;
    for (const p of PREFIX) {
      if (t.startsWith(p)) t = t.slice(p.length);
    }
    if (t === before) break;
  }
  for (const s of SUFFIX) {
    if (t.endsWith(s)) t = t.slice(0, -s.length);
  }
  return t
    .replace(/^[的了和与及或]+/, '')
    .replace(/[的了]+$/, '')
    .trim();
}

/** 概念抽取:引号术语优先;「A 与 B」这类并列对加权(它们通常是辨析对象)。 */
function extractConcepts(stem: string): string[] {
  const score = new Map<string, number>();
  const order: string[] = [];

  const push = (raw: string, bonus = 0) => {
    const t = cleanToken(raw);
    const len = [...t].length;
    if (len < 2 || len > 12) return;
    if (!/[\u4e00-\u9fa5A-Za-z]/.test(t)) return;
    if (/^[\d.\s]+$/.test(t) || isStopTerm(t)) return;
    if (!score.has(t)) {
      score.set(t, bonus);
      order.push(t);
    } else {
      score.set(t, (score.get(t) ?? 0) + bonus);
    }
  };

  // 1) 引号里的术语最可靠
  for (const quoted of stem.match(/[“"「『]([^”"」』]{2,12})[”"」』]/g) ?? []) {
    push(quoted.slice(1, -1), 3);
  }

  // 2) 按标点切分,再按连接词切分
  for (const chunk of stem.split(/[，,。；;：:、？！?!（）()【】[\]\s]+/)) {
    let last: string | null = null;
    let pair = false;
    for (const part of chunk.split(/(以及|进行|与|和|及|或)/)) {
      if (!part) continue;
      if (PAIR_JOIN.test(part)) {
        pair = true;
        continue;
      }
      if (part === '进行' || part === '以及') {
        pair = false;
        continue;
      }
      const before = order.length;
      push(part, pair ? 2 : 0);
      if (order.length > before) {
        const term = order[order.length - 1];
        if (pair && last) score.set(last, (score.get(last) ?? 0) + 2);
        last = term;
        pair = false;
      }
    }
  }

  return order.sort((a, b) => (score.get(b) ?? 0) - (score.get(a) ?? 0));
}

function extractConstraints(text: string): string[] {
  const out: string[] = [];
  if (/不正确|不属于|错误的|不包括|除外/.test(text)) {
    out.push('本题要选「不正确 / 不属于」的选项，逐项判定时需反向核对');
  }
  if (/多选|至少两项|多项选择/.test(text)) {
    out.push('可能为多选：需逐项核对，不能只取一项');
  } else if (/单选|只有一项/.test(text)) {
    out.push('单选：只有一个选项成立');
  }
  return out;
}

/** 题目/问题 → 检索计划(纯函数,便于单测与回归)。 */
export function planSearch(text: string): SearchPlan {
  const raw = (text ?? '').trim();
  const stem = stripMarkers(stripOptions(raw));
  const constraints = extractConstraints(raw);
  const concepts = extractConcepts(stem).slice(0, 5);
  const queries: string[] = [];

  const add = (q: string) => {
    const s = q.trim().replace(/\s+/g, ' ');
    if (!s || s.length > 64 || queries.includes(s)) return;
    if (FORBIDDEN.some((w) => s.includes(w))) return;
    queries.push(s);
  };

  if (concepts.length >= 2) {
    add(`${concepts[0]} 定义 原理`);
    add(`${concepts[1]} 定义 原理`);
    add(`${concepts[0]} ${concepts[1]} 区别 联系`);
    if (concepts[2]) add(`${concepts[0]} ${concepts[1]} ${concepts[2]} 推导 条件`);
  } else if (concepts.length === 1) {
    add(`${concepts[0]} 定义 原理`);
    add(`${concepts[0]} 原理 推导 条件`);
  }
  // 兜底:概念不足时用「去掉标记后的题干」检索(仍不含答案/解析等词)
  if (queries.length < 2) {
    const fallback = stem
      .replace(/\s+/g, ' ')
      .replace(/[？?！!。.,，；;：:、\s]+$/g, '')
      .trim()
      .slice(0, 48);
    add(fallback);
  }

  return { concepts, constraints, queries: queries.slice(0, MAX_QUERIES) };
}

/** 只取检索式(发送链路最常用)。 */
export const planSearchQueries = (text: string): string[] => planSearch(text).queries;
