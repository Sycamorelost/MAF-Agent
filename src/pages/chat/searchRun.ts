/**
 * 联网检索执行(P0-1 + P1-1):按查询规划并发检索、合并去重,证据不足时再做一轮有限补检。
 *
 * 与旧的 `searchTest(原文)` 的区别:检索单位是「概念/关系」而不是整道题,
 * 因此召回的是定义与原理,而不是题库站的「参考答案」。
 */

import * as ipc from '../../lib/ipc';
import type { SourceItem } from '../../lib/ipc/websearch';
import { planSearchQueries } from './searchPlan';
import { mergeSources } from './searchEvidence';

/** 准备阶段总超时:超时降级为「本轮无联网证据」,不阻塞回答。 */
export const SEARCH_TIMEOUT_MS = 9000;
/** 第一轮并发条数(其余留作补检)。 */
const PRIMARY_QUERIES = 3;
/** 合并后少于该条数视为证据不足,触发第二轮补检。 */
const WEAK_THRESHOLD = 2;

function timeout(ms: number): Promise<'timeout'> {
  return new Promise((resolve) => setTimeout(() => resolve('timeout'), ms));
}

/** 并发执行一批检索式;全部失败时抛出首个错误原因,超时返回 null。 */
async function searchSome(queries: string[], timeoutMs: number): Promise<SourceItem[][] | null> {
  if (queries.length === 0) return [];
  const all = Promise.allSettled(queries.map((q) => ipc.searchTest(q)));
  const raced = await Promise.race([all, timeout(timeoutMs)]);
  if (raced === 'timeout') return null;
  const groups = raced
    .filter((r): r is PromiseFulfilledResult<SourceItem[]> => r.status === 'fulfilled')
    .map((r) => r.value);
  if (groups.length === 0) {
    const first = raced.find((r): r is PromiseRejectedResult => r.status === 'rejected');
    throw first?.reason ?? new Error('联网搜索失败');
  }
  return groups;
}

/**
 * 规划 → 并发检索 → 合并;可靠来源不足 2 条时补跑剩余检索式(共最多 4 条)。
 * 返回 null 表示本轮无可用证据(调用方按「无联网」继续,不报错)。
 */
export async function runPlannedSearch(
  text: string,
  timeoutMs = SEARCH_TIMEOUT_MS,
): Promise<SourceItem[] | null> {
  const queries = planSearchQueries(text);
  if (queries.length === 0) return null;

  const primary = await searchSome(queries.slice(0, PRIMARY_QUERIES), timeoutMs);
  const first = primary ? mergeSources(primary) : [];
  if (first.length >= WEAK_THRESHOLD || queries.length <= PRIMARY_QUERIES || !primary) {
    return first.length > 0 ? first : null;
  }
  try {
    const extra = await searchSome(queries.slice(PRIMARY_QUERIES), Math.max(2500, Math.round(timeoutMs / 3)));
    if (!extra) return first;
    const merged = mergeSources([first, ...extra]);
    return merged.length > 0 ? merged : null;
  } catch {
    // 补检失败不影响第一轮结果
    return first;
  }
}
