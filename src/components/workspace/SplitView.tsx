import { Fragment, useRef, useState, type ReactNode } from 'react';

import type { PaneNode, TreeNode } from '../../lib/workspace/tree';

interface Props {
  node: TreeNode;
  activeId: string | null;
  renderPane: (node: PaneNode) => ReactNode;
  onResize: (splitId: string, sizes: number[]) => void;
}

const DIVIDER = 6;
const MIN_FRACTION = 0.08;

/** 递归渲染分割树:横向/纵向 flex,分割线可拖动调整比例。 */
export function SplitView({ node, activeId, renderPane, onResize }: Props) {
  if (node.type === 'pane') return <>{renderPane(node)}</>;
  return (
    <SplitBranch
      node={node}
      activeId={activeId}
      renderPane={renderPane}
      onResize={onResize}
    />
  );
}

interface BranchProps extends Props {
  node: Extract<TreeNode, { type: 'split' }>;
}

function SplitBranch({ node, activeId, renderPane, onResize }: BranchProps) {
  const boxRef = useRef<HTMLDivElement>(null);
  const [draft, setDraft] = useState<{ id: string; sizes: number[] } | null>(null);
  const dragRef = useRef<{
    index: number;
    start: number;
    totalPx: number;
    sizes: number[];
    latest: number[];
  } | null>(null);

  const sizes = draft?.id === node.id ? draft.sizes : node.sizes;
  const row = node.direction === 'row';

  const onPointerDown = (index: number) => (e: React.PointerEvent<HTMLDivElement>) => {
    e.preventDefault();
    const box = boxRef.current;
    if (!box) return;
    const totalPx = (row ? box.clientWidth : box.clientHeight) - DIVIDER * (node.children.length - 1);
    if (totalPx <= 0) return;
    dragRef.current = {
      index,
      start: row ? e.clientX : e.clientY,
      totalPx,
      sizes: [...sizes],
      latest: [...sizes],
    };

    const onMove = (ev: PointerEvent) => {
      const d = dragRef.current;
      if (!d) return;
      const deltaPx = (row ? ev.clientX : ev.clientY) - d.start;
      const delta = deltaPx / d.totalPx;
      const a = d.sizes[d.index];
      const b = d.sizes[d.index + 1];
      const minShift = MIN_FRACTION - a;
      const maxShift = b - MIN_FRACTION;
      if (maxShift < minShift) return;
      const shift = Math.max(minShift, Math.min(delta, maxShift));
      const next = [...d.sizes];
      next[d.index] = a + shift;
      next[d.index + 1] = b - shift;
      d.latest = next;
      setDraft({ id: node.id, sizes: next });
    };
    const onUp = () => {
      const d = dragRef.current;
      dragRef.current = null;
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      setDraft(null);
      if (d) onResize(node.id, d.latest);
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  };

  return (
    <div ref={boxRef} className={`wsp-split is-${node.direction}`}>
      {node.children.map((child, i) => (
        <Fragment key={child.id}>
          {i > 0 && (
            <div
              className={`wsp-divider is-${node.direction}`}
              role="separator"
              aria-orientation={row ? 'vertical' : 'horizontal'}
              aria-label="调整面板比例"
              onPointerDown={onPointerDown(i - 1)}
            />
          )}
          <div
            className="wsp-split-cell"
            style={{ flexGrow: sizes[i] ?? 1, flexBasis: 0 }}
          >
            <SplitView
              node={child}
              activeId={activeId}
              renderPane={renderPane}
              onResize={onResize}
            />
          </div>
        </Fragment>
      ))}
    </div>
  );
}
