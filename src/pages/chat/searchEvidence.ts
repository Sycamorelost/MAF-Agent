/**
 * 证据块组装(P0-3):把检索结果整理成「可分级、可追溯」的结构化证据,替代原来的
 * 「[n] 标题 / URL / 摘要」。
 *
 * 关键点:每条来源都带「证据类型」——答案页只能作待验证线索;同一 URL 跨检索式合并;
 * 总量上限 6 条,避免注入膨胀。
 */

import type { SourceItem } from '../../lib/ipc/websearch';

/** 注入证据条数上限(与后端质量门配合,再多只会稀释注意力)。 */
export const MAX_SOURCES = 6;
/** 单条片段字符上限。 */
export const MAX_FRAGMENT = 400;

/** URL → 展示用域名。 */
export function domainOf(url: string): string {
  const rest = url.includes('://') ? url.slice(url.indexOf('://') + 3) : url;
  const host = rest.split(/[/?#]/)[0].split('@').pop()?.split(':')[0] ?? '';
  return host.toLowerCase().replace(/^www\./, '') || '未知来源';
}

/** URL 规范化:去 fragment、去跟踪参数、去尾部斜杠,用于跨检索式去重。 */
export function normalizeUrl(url: string): string {
  const base = url.split('#')[0].trim();
  const [head, query] = base.split('?');
  const kept = (query ?? '')
    .split('&')
    .filter((p) => p && !/^(utm_|from=|spm=|src=|ref=|share_token=)/.test(p));
  // 「?」前后的空白与斜杠要去干净:去尾斜杠后可能留下空格,
  // 再次规范化会继续 trim → 必须在这里一次收敛,保证幂等。
  const out = head.trim().replace(/\/+$/, '').trim().toLowerCase();
  return (kept.length ? `${out}?${kept.join('&')}` : out).trim();
}

/** 多条子查询的结果合并:URL 去重、同域最多 2 条、总量截断并重新编号。 */
export function mergeSources(groups: SourceItem[][], limit = MAX_SOURCES): SourceItem[] {
  const seen = new Set<string>();
  const perHost = new Map<string, number>();
  const out: SourceItem[] = [];
  for (const item of groups.flat()) {
    if (out.length >= limit) break;
    const key = normalizeUrl(item.url);
    if (!key || seen.has(key)) continue;
    const host = domainOf(item.url);
    const used = perHost.get(host) ?? 0;
    if (used >= 2) continue;
    seen.add(key);
    perHost.set(host, used + 1);
    out.push(item);
  }
  // 编号必须在合并后重排:不同检索式各自从 1 开始
  return out.map((item, index) => ({ ...item, id: index + 1 }));
}

const RULES = `使用规则：
- 结论句必须能对应到某条片段或题干推导，否则标注「需核实」。
- 「结论」级来源（只给答案、无推导）只能作为待验证线索，不得作为结论依据；与推导冲突时以推导为准并说明分歧。
- 多源冲突时并列列出各源说法，并写明裁决依据（权威性 / 时间 / 与推导一致性）。
- 只有单一来源支撑的结论标注「单一来源」；证据不足标「来源不足」，来源矛盾标「来源冲突（已并列）」。
- 需要正文细节、核对单一来源或验证片段是否断章取义时，直接用 web_fetch 打开上面已给出的 URL，不要用同一检索式重复搜索。
- 每个子问题最多补检 2 次：优先换关键词或换来源；只有 web_fetch 失败（超时 / 403 / 空正文）才回退到检索补检，且同一地址不重复抓取。`;

function fragment(text: string): string {
  const flat = text.replace(/\s+/g, ' ').trim();
  const chars = [...flat];
  return chars.length > MAX_FRAGMENT ? `${chars.slice(0, MAX_FRAGMENT).join('')}…` : flat;
}

/** 注入时间的本地格式(YYYY-MM-DD HH:mm),供模型判断证据新鲜度。 */
export function formatFetchedAt(d: Date = new Date()): string {
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
}

/** 生成注入给模型的证据块(空来源返回空串,调用方据此跳过注入)。 */
export function buildEvidenceBlock(sources: SourceItem[], now: Date = new Date()): string {
  if (sources.length === 0) return '';
  const rows = sources.map((s) => {
    const date = (s.published ?? '').slice(0, 10) || '日期未知';
    const kind = s.evidence || '观点';
    const text = fragment(s.summary?.trim() || s.snippet || '（无摘要）');
    // 带上完整 URL:模型需要原文时可直接 web_fetch,不必用同一检索式重搜
    const link = s.url?.trim() ? `URL：${s.url.trim()}` : 'URL：（该条只有摘要，需另行核实）';
    return `[${s.id}] ${s.title} | ${domainOf(s.url)} | ${date} | 证据类型：${kind}\n${link}\n片段：${text}`;
  });
  return `【联网证据 · 共 ${sources.length} 条 · 检索于 ${formatFetchedAt(now)}】\n${rows.join('\n\n')}\n\n${RULES}`;
}
