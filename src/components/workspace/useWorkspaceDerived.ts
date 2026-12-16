//! 工作区分屏的派生数据:面板索引、标签、检查器入口。
//! 纯派生,不持有状态,避免 WorkspacePage 继续膨胀。

import { useMemo } from 'react';

import type { PaneNode } from '../../lib/workspace/tree';

export interface InspectorEntry {
  key: string;
  label: string;
  hint: string;
  checked: boolean;
}

export function useWorkspaceDerived(
  leaves: PaneNode[],
  sessions: { id: string; title: string }[],
) {
  const paneMap = useMemo(() => new Map(leaves.map((n) => [n.id, n])), [leaves]);

  /** 已打开检查器分屏的会话(同一会话只保留一个检查器面板) */
  const inspectorSessionIds = useMemo(
    () =>
      new Set(
        leaves
          .filter((n) => n.pane.kind === 'inspector' && n.pane.sessionId)
          .map((n) => n.pane.sessionId as string),
      ),
    [leaves],
  );

  /** 检查器入口:按会话面板列出,已打开的标记 checked */
  const inspectorItems = useMemo<InspectorEntry[]>(
    () =>
      leaves
        .filter((n) => n.pane.kind === 'session' && n.pane.sessionId)
        .map((n, i) => ({
          key: n.id,
          label: sessions.find((s) => s.id === n.pane.sessionId)?.title || '未命名会话',
          hint: `面板 ${i + 1}`,
          checked: inspectorSessionIds.has(n.pane.sessionId as string),
        })),
    [leaves, sessions, inspectorSessionIds],
  );

  return { paneMap, inspectorSessionIds, inspectorItems };
}
