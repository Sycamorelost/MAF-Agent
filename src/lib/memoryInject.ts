//! 记忆注入策略工具(迭代 D3.1 / D3.5)。
//!
//! token 估算规则与后端 src-tauri/src/memory/budget.rs 保持一致:字符数 / 2 上取整。

import type { MemoryStrategy } from './ipc';

/** 注入预算上限(tokens),与后端 MEMORY_BUDGET_TOKENS 一致。 */
export const MEMORY_BUDGET_TOKENS = 2000;

/** 估算文本 token 数:字符数 / 2 上取整。 */
export function estimateTokens(text: string): number {
  return Math.ceil(text.length / 2);
}

/**
 * 按一级~三级 markdown 标题切分正文,提取指定章节(含标题行)。
 * wanted 为前缀匹配:如「待办」可命中「待办 / 未决问题」。
 */
export function extractSections(body: string, wanted: string[]): string {
  const lines = body.split('\n');
  const out: string[] = [];
  let taking = false;
  for (const line of lines) {
    const m = /^#{1,3}\s+(.*)$/.exec(line.trim());
    if (m) {
      const title = m[1].trim();
      taking = wanted.some((w) => title === w || title.startsWith(w));
    }
    if (taking) out.push(line);
  }
  return out.join('\n').trim();
}

/**
 * 按策略计算实际注入的记忆正文:
 *   full    — 全文
 *   summary — 仅「会话摘要」节
 *   hybrid  — 「会话摘要」+「关键事实与结论」+「用户偏好与约束」+「待办」+「文档摘要」
 *   none    — 不注入
 * 摘要类策略提取不到任何章节时回退全文,避免模型完全丢失上下文。
 */
export function injectByStrategy(body: string, strategy: MemoryStrategy): string {
  if (!body.trim() || strategy === 'none') return '';
  if (strategy === 'full') return body;
  const wanted =
    strategy === 'summary'
      ? ['会话摘要']
      : ['会话摘要', '关键事实与结论', '用户偏好与约束', '待办', '文档摘要'];
  const picked = extractSections(body, wanted);
  return picked || body;
}

/** 截断提示标记:预留其长度,保证截断后总长不超过预算。 */
const TRUNC_MARK = '\n\n…(记忆过长,已截断)';

type BudgetSection = { text: string; dropRank: number | null };

function dropRank(title: string | null): number | null {
  if (!title || title.startsWith('会话摘要') || title.startsWith('关键事实与结论')) return null;
  if (title.startsWith('资料')) return 0;
  if (title.startsWith('文档摘要')) return 1;
  if (title.startsWith('用户偏好与约束')) return 2;
  if (title.startsWith('待办')) return 3;
  return -1; // 自定义节先于标准低优先级节丢弃
}

function splitBudgetSections(body: string): BudgetSection[] {
  const chunks: string[][] = [[]];
  const ranks: Array<string | null> = [null];
  for (const line of body.split('\n')) {
    const heading = /^#{1,3}\s+(.*)$/.exec(line.trim());
    if (heading && chunks[chunks.length - 1].length > 0) {
      chunks.push([]);
      ranks.push(heading[1].trim());
    } else if (heading && ranks.length === 1 && chunks[0].length === 0) {
      ranks[0] = heading[1].trim();
    }
    chunks[chunks.length - 1].push(line);
  }
  return chunks.map((lines, index) => ({
    text: lines.join('\n'),
    dropRank: dropRank(ranks[index]),
  }));
}

function hardTruncate(injected: string): string {
  const limit = MEMORY_BUDGET_TOKENS * 2;
  let keep = Math.max(0, limit - TRUNC_MARK.length);
  const last = keep > 0 ? injected.charCodeAt(keep - 1) : 0;
  if (last >= 0xd800 && last <= 0xdbff) keep -= 1;
  return `${injected.slice(0, keep)}${TRUNC_MARK}`;
}

/**
 * 注入前预算护栏:先按「自定义节 → 资料 → 文档摘要 → 偏好 → 待办」
 * 的顺序丢节,始终保留摘要与关键事实;仍超限才硬截断。
 * 截断后总长(含标记)不超过 MEMORY_BUDGET_TOKENS * 2 字符,
 * 且不会把代理对(emoji 等)切成孤立的高位字符。
 */
export function enforceBudget(injected: string): string {
  const limit = MEMORY_BUDGET_TOKENS * 2;
  if (injected.length <= limit) return injected;
  const sections = splitBudgetSections(injected);
  for (const rank of [-1, 0, 1, 2, 3]) {
    while (sections.some((section) => section.dropRank === rank)) {
      const index = sections.findIndex((section) => section.dropRank === rank);
      sections.splice(index, 1);
      const candidate = sections.map((section) => section.text).join('\n');
      if (candidate.length + TRUNC_MARK.length <= limit) {
        return `${candidate}${TRUNC_MARK}`;
      }
    }
  }
  return hardTruncate(sections.map((section) => section.text).join('\n'));
}
