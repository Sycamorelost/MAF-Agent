import { useEffect, useState } from 'react';

import type { SplitEdge } from '../../lib/workspace/tree';

export interface SessionDragState {
  sessionId: string;
  title: string;
  x: number;
  y: number;
  zone: string | null;
}

/**
 * 侧栏会话拖入工作区:指针位置命中面板热区时高亮,松手后绑定或分屏。
 *
 * 与 dnd-kit 的标签拖拽共用同一套 `data-zone` 热区,因此这里只监听全局事件、
 * 用 `elementFromPoint` 反查热区,不额外维护拖拽库实例。
 */
export function useSessionDrag(
  bindSession: (paneId: string, sessionId: string) => void,
  splitWithSession: (paneId: string, edge: SplitEdge, sessionId: string) => void,
): SessionDragState | null {
  const [sessDrag, setSessDrag] = useState<SessionDragState | null>(null);

  useEffect(() => {
    const zoneAt = (x: number, y: number): string | null => {
      const el = document.elementFromPoint(x, y) as HTMLElement | null;
      return el?.closest<HTMLElement>('[data-zone]')?.dataset.zone ?? null;
    };
    const onMove = (e: Event) => {
      const d = (e as CustomEvent).detail as { sessionId: string; title: string; x: number; y: number };
      setSessDrag({ ...d, zone: zoneAt(d.x, d.y) });
    };
    const onEnd = (e: Event) => {
      const d = (e as CustomEvent).detail as { sessionId: string; title: string; x: number; y: number };
      const zone = zoneAt(d.x, d.y);
      setSessDrag(null);
      if (!zone) return;
      const [paneId, edge] = zone.split(':');
      if (!paneId || !edge) return;
      if (edge === 'center') bindSession(paneId, d.sessionId);
      else splitWithSession(paneId, edge as SplitEdge, d.sessionId);
    };
    window.addEventListener('session-drag-move', onMove);
    window.addEventListener('session-drag-end', onEnd);
    return () => {
      window.removeEventListener('session-drag-move', onMove);
      window.removeEventListener('session-drag-end', onEnd);
    };
  }, [bindSession, splitWithSession]);

  return sessDrag;
}
