/**
 * P1-5 / V64:侧栏会话标签筛选 hook。
 * 从 sessions 派生:所有标签去重列表 + 当前选中标签,并返回筛选后的会话列表。
 * 把 Sidebar.tsx 的分组逻辑抽出来,避免单文件体积守卫超限。
 */
import { useMemo, useState } from 'react';

import type { SessionRow } from '../../lib/ipc';

/** 拆分逗号分隔标签字符串并 trim 去空。 */
export function splitTags(tags: string): string[] {
  return tags
    .split(',')
    .map((t) => t.trim())
    .filter((t) => t.length > 0);
}

export interface SessionTagFilter {
  /** 当前选中的标签筛选(null = 不筛选) */
  tagFilter: string | null;
  /** 所有可用标签去重列表(按字母序) */
  allTags: string[];
  /** 切换标签筛选(null = 清除) */
  setTagFilter: (tag: string | null) => void;
  /** 应用标签筛选后的会话列表(未归档) */
  filtered: SessionRow[];
}

export function useSessionTagFilter(sessions: SessionRow[]): SessionTagFilter {
  const [tagFilter, setTagFilter] = useState<string | null>(null);

  const allTags = useMemo(() => {
    const set = new Set<string>();
    for (const s of sessions) {
      for (const t of splitTags(s.tags)) set.add(t);
    }
    return [...set].sort();
  }, [sessions]);

  const filtered = useMemo(
    () => (tagFilter ? sessions.filter((s) => splitTags(s.tags).includes(tagFilter)) : sessions),
    [sessions, tagFilter],
  );

  return { tagFilter, allTags, setTagFilter, filtered };
}
