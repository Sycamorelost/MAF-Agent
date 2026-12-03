//! 附件中心的纯筛选/排序逻辑(页面与「从附件中心导入」选择器共用)。
//!
//! 只依赖 listAllAttachments 已返回的字段,不需要额外请求;
//! 全部为纯函数,便于单测。

import type { AttachmentEntry, AttachmentMeta } from '../ipc';

export type KindFilter = 'all' | AttachmentMeta['kind'];

export interface AttachmentFilter {
  /** 文件名关键字(不区分大小写) */
  q?: string;
  /** 'all' 或某个会话 id;缺省视为全部 */
  sessionId?: string | null;
  kind?: KindFilter;
}

export function filterEntries(
  entries: AttachmentEntry[],
  { q = '', sessionId = 'all', kind = 'all' }: AttachmentFilter,
): AttachmentEntry[] {
  const kw = q.trim().toLowerCase();
  return entries.filter((e) => {
    if (sessionId && sessionId !== 'all' && e.session_id !== sessionId) return false;
    if (kind !== 'all' && e.meta.kind !== kind) return false;
    if (kw && !e.meta.name.toLowerCase().includes(kw)) return false;
    return true;
  });
}

export interface SessionOption {
  id: string;
  title: string;
  /** 该会话下的文件数(按全部条目统计,不受当前筛选影响) */
  count: number;
  /** 所属项目 id(null = 普通会话) */
  projectId: string | null;
}

/** 按会话聚合(保持「最近有文件」的会话在前)。
 *  projectOf 用于把会话映射到所属项目;缺省时 projectId 一律为 null。 */
export function sessionOptions(
  entries: AttachmentEntry[],
  projectOf?: (sessionId: string) => string | null,
): SessionOption[] {
  const map = new Map<string, SessionOption & { latest: string }>();
  for (const e of entries) {
    const cur = map.get(e.session_id);
    if (!cur) {
      map.set(e.session_id, {
        id: e.session_id,
        title: e.session_title || e.session_id,
        count: 1,
        projectId: projectOf?.(e.session_id) ?? null,
        latest: e.created,
      });
    } else {
      cur.count += 1;
      if (e.created > cur.latest) cur.latest = e.created;
    }
  }
  return [...map.values()]
    .sort((a, b) => b.latest.localeCompare(a.latest))
    .map(({ id, title, count, projectId }) => ({ id, title, count, projectId }));
}

/** 分组用的项目最小信息(ProjectRow 可直接传入)。 */
export interface ScopeProject {
  id: string;
  name: string;
}

export interface ScopeGroups {
  /** 按 projects 顺序排列、只含有文件会话的项目;空项目不出现 */
  projectGroups: { id: string; name: string; items: SessionOption[] }[];
  /** 未归属任何项目的会话(保持 options 原顺序) */
  loose: SessionOption[];
}

/** 把会话选项分成「项目 / 会话」两组,供左侧会话范围渲染。 */
export function scopeGroups(
  options: SessionOption[],
  projects: readonly ScopeProject[],
): ScopeGroups {
  const byProject = new Map<string, { id: string; name: string; items: SessionOption[] }>();
  for (const p of projects) {
    if (!byProject.has(p.id)) byProject.set(p.id, { id: p.id, name: p.name, items: [] });
  }
  const loose: SessionOption[] = [];
  for (const o of options) {
    const g = o.projectId ? byProject.get(o.projectId) : undefined;
    if (g) g.items.push(o);
    else loose.push(o);
  }
  return {
    projectGroups: [...byProject.values()].filter((g) => g.items.length > 0),
    loose,
  };
}

export type SortKey = 'name' | 'size' | 'chunks' | 'time' | 'refs';
export type SortDir = 'asc' | 'desc';

const valueOf = (e: AttachmentEntry, key: SortKey): number | string => {
  switch (key) {
    case 'name':
      return e.meta.name.toLowerCase();
    case 'size':
      return e.meta.size;
    case 'chunks':
      return e.meta.chunk_count ?? 0;
    case 'refs':
      return e.reference_count;
    default:
      return e.created;
  }
};

/** 稳定排序;字符串用中文/英文混排比较,数字直接相减。 */
export function sortEntries(
  entries: AttachmentEntry[],
  key: SortKey,
  dir: SortDir = 'desc',
): AttachmentEntry[] {
  const sign = dir === 'asc' ? 1 : -1;
  return [...entries].sort((a, b) => {
    const va = valueOf(a, key);
    const vb = valueOf(b, key);
    const base =
      typeof va === 'string' && typeof vb === 'string'
        ? va.localeCompare(vb, 'zh-Hans-CN')
        : Number(va) - Number(vb);
    return base * sign;
  });
}
