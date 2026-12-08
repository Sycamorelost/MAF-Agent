import type { SessionRow } from '../../lib/ipc';
import type { ProjectRow } from '../../lib/ipc/projects';

/** 归档中心的纯过滤/排序/选择逻辑:不碰 IPC,便于单测与大数据量复用。 */

export type ArchiveKind = 'sessions' | 'projects';

export function normalizeQuery(query: string): string {
  return query.trim().toLowerCase().replace(/\s+/g, ' ');
}

/** 多个字段拼成同一搜索文本;多个关键词需全部命中(AND)。 */
export function matchesQuery(fields: ReadonlyArray<string | null | undefined>, query: string): boolean {
  const normalized = normalizeQuery(query);
  if (!normalized) return true;
  const haystack = fields
    .filter((field): field is string => typeof field === 'string' && field.length > 0)
    .join(' ')
    .toLowerCase();
  return normalized.split(' ').every((token) => haystack.includes(token));
}

function timeValue(value: string): number {
  const parsed = Date.parse(value);
  return Number.isNaN(parsed) ? 0 : parsed;
}

function sortByUpdated<T extends { updated: string }>(items: readonly T[]): T[] {
  return [...items].sort((a, b) => timeValue(b.updated) - timeValue(a.updated));
}

export function filterSessions(
  items: readonly SessionRow[],
  query: string,
  projectNames: Readonly<Record<string, string>> = {},
): SessionRow[] {
  const sorted = sortByUpdated(items);
  if (!normalizeQuery(query)) return sorted;
  return sorted.filter((item) =>
    matchesQuery([item.title, item.project_id ? projectNames[item.project_id] : ''], query),
  );
}

export function filterProjects(items: readonly ProjectRow[], query: string): ProjectRow[] {
  const sorted = sortByUpdated(items);
  if (!normalizeQuery(query)) return sorted;
  return sorted.filter((item) => matchesQuery([item.name, item.path], query));
}

/** 勾选/取消单个 id,返回新集合。 */
export function toggleSelection(selected: ReadonlySet<string>, id: string): Set<string> {
  const next = new Set(selected);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  return next;
}

export function selectAllVisible(ids: readonly string[]): Set<string> {
  return new Set(ids);
}

/** 搜索条件收窄后剔除不可见项,避免批量操作影响被隐藏的记录。 */
export function pruneSelection(selected: ReadonlySet<string>, visibleIds: readonly string[]): Set<string> {
  const visible = new Set(visibleIds);
  return new Set([...selected].filter((id) => visible.has(id)));
}
