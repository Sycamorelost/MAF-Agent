import { useDroppable } from '@dnd-kit/core';

import type { SplitEdge } from '../../lib/workspace/tree';

type Zone = SplitEdge | 'center';

const ZONES: Array<{ edge: Zone; label: string }> = [
  { edge: 'left', label: '分屏到左侧' },
  { edge: 'right', label: '分屏到右侧' },
  { edge: 'top', label: '分屏到上方' },
  { edge: 'bottom', label: '分屏到下方' },
  { edge: 'center', label: '放在此面板' },
];

interface Props {
  paneId: string;
  /** 侧栏拖拽(非 dnd-kit)时由页面计算的悬停区域 */
  hoverZone?: string | null;
}

function Zone({ paneId, edge, label, hoverZone }: {
  paneId: string;
  edge: Zone;
  label: string;
  hoverZone?: string | null;
}) {
  const id = `zone:${paneId}:${edge}`;
  const { isOver, setNodeRef } = useDroppable({ id, data: { type: 'zone', paneId, edge } });
  const on = isOver || hoverZone === `${paneId}:${edge}`;
  return (
    <div
      ref={setNodeRef}
      data-zone={`${paneId}:${edge}`}
      className={`wsp-dz-zone is-${edge}${on ? ' is-over' : ''}`}
    >
      <span className="wsp-dz-tip">{label}</span>
    </div>
  );
}

/** 分屏热区:拖拽期间覆盖在面板上,四向分屏 + 中心。 */
export function SplitDropZones({ paneId, hoverZone }: Props) {
  return (
    <div className="wsp-dz" aria-hidden="true">
      {ZONES.map((z) => (
        <Zone key={z.edge} paneId={paneId} edge={z.edge} label={z.label} hoverZone={hoverZone} />
      ))}
    </div>
  );
}
