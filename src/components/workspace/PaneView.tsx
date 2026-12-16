import { lazy, Suspense, useMemo } from 'react';
import { useDraggable } from '@dnd-kit/core';

import { IconDrag, IconFileText, IconX } from '../icons';
import { Dropdown } from '../Dropdown';
import { DocPane } from './DocPane';
import { SplitDropZones } from './SplitDropZones';
import type { PaneNode } from '../../lib/workspace/tree';
import type { PaneKind } from '../../lib/workspace/panes';

const ChatPage = lazy(() => import('../../pages/chat/ChatPage'));
/** 检查器(工具流/验证/交付/评审)只在检查器分屏里用,按需加载,不压工作区页入口体积。 */
const Inspector = lazy(() =>
  import('../inspector/Inspector').then((mod) => ({ default: mod.Inspector })),
);

interface Props {
  node: PaneNode;
  active: boolean;
  /** 多面板时会话页使用紧凑工具条 */
  compact: boolean;
  /** 拖拽中才渲染分屏热区 */
  dragging: boolean;
  hoverZone?: string | null;
  sessions: { id: string; title: string }[];
  /** 该会话是否已有检查器分屏 */
  inspectorOpen: boolean;
  onToggleInspector: () => void;
  /** 检查器面板切换绑定的会话 */
  onBindInspector: (sessionId: string) => void;
  onActivate: () => void;
  onBind: (sessionId: string | null) => void;
  onClose: () => void;
}

/** 一个面板:标题栏(可拖拽吸附) + 内容(原 ChatPage / DocPane)。 */
export function PaneView({
  node,
  active,
  compact,
  dragging,
  hoverZone,
  sessions,
  inspectorOpen,
  onToggleInspector,
  onBindInspector,
  onActivate,
  onBind,
  onClose,
}: Props) {
  const pane = node.pane;
  const kind: PaneKind = pane.kind;
  const sessionTitle = useMemo(() => {
    if (kind === 'doc' || !pane.sessionId) return '';
    return sessions.find((s) => s.id === pane.sessionId)?.title || '未命名会话';
  }, [kind, pane.sessionId, sessions]);

  const title =
    kind === 'doc'
      ? (pane.doc?.name ?? '文件')
      : kind === 'inspector'
        ? `检查器 · ${sessionTitle || '未绑定'}`
        : (sessionTitle || '选择会话');

  const { attributes, listeners, setNodeRef, isDragging } = useDraggable({
    id: `move:${node.id}`,
    data: { type: 'pane', paneId: node.id, label: title },
  });

  const sessionItems = useMemo(
    () => [
      // 检查器必须绑定会话,不提供「清空」项
      ...(kind === 'inspector'
        ? []
        : [{ key: '__none__', label: '选择会话…', checked: !pane.sessionId }]),
      ...sessions.map((s) => ({
        key: s.id,
        label: s.title || '未命名会话',
        checked: s.id === pane.sessionId,
      })),
    ],
    [kind, sessions, pane.sessionId],
  );

  return (
    <section
      ref={setNodeRef}
      className={`wsp-cell${active ? ' is-active' : ''}${isDragging ? ' is-dragging' : ''}`}
      onPointerDown={onActivate}
    >
      <header
        className="wsp-pane-head"
        {...attributes}
        {...listeners}
        title="按住可拖拽到面板边缘分屏"
      >
        <span className="wsp-pane-grip" aria-hidden="true"><IconDrag size={12} /></span>
        {kind === 'doc' ? (
          <span className="wsp-pane-title" title={pane.doc?.path}>
            <IconFileText size={12} />
            <span className="wsp-pane-name">{title}</span>
          </span>
        ) : (
          <span className="wsp-pane-pick" onPointerDown={(e) => e.stopPropagation()}>
            <Dropdown
              label={<span className="wsp-pane-name">{title}</span>}
              items={sessionItems}
              minWidth={200}
              emptyText="还没有会话"
              title={kind === 'inspector' ? '切换检查器绑定的会话' : '切换该面板的会话'}
              ariaLabel={kind === 'inspector' ? '切换检查器绑定的会话' : '切换该面板的会话'}
              triggerClassName="wsp-pane-select"
              onSelect={(key) => {
                if (key === '__none__') {
                  if (kind === 'session') onBind(null);
                  return;
                }
                if (kind === 'inspector') onBindInspector(key);
                else onBind(key);
              }}
            />
          </span>
        )}
        <span className="wsp-pane-spacer" />
        <button
          type="button"
          className="wsp-icon-btn wsp-pane-x"
          title="关闭面板"
          aria-label="关闭面板"
          onPointerDown={(e) => e.stopPropagation()}
          onClick={onClose}
        >
          <IconX size={12} />
        </button>
      </header>

      <div className="wsp-pane-body">
        {kind === 'inspector' && pane.sessionId ? (
          <Suspense fallback={<div className="wsp-empty">加载中…</div>}>
            <Inspector sessionId={pane.sessionId} />
          </Suspense>
        ) : kind === 'doc' && pane.doc ? (
          <DocPane
            path={pane.doc.path}
            name={pane.doc.name}
            sessionId={pane.doc.sessionId}
            paneId={node.id}
          />
        ) : pane.sessionId ? (
          <Suspense fallback={<div className="wsp-empty">加载中…</div>}>
            <ChatPage
              sessionIdOverride={pane.sessionId}
              compactTools={compact}
              inspectorOpen={inspectorOpen}
              onToggleInspector={onToggleInspector}
            />
          </Suspense>
        ) : (
          <SessionEmpty sessions={sessions} onPick={onBind} />
        )}
      </div>

      {dragging && <SplitDropZones paneId={node.id} hoverZone={hoverZone} />}
    </section>
  );
}

/** 未绑定会话的占位:主题化下拉直接选中。 */
function SessionEmpty({
  sessions,
  onPick,
}: {
  sessions: { id: string; title: string }[];
  onPick: (sessionId: string) => void;
}) {
  return (
    <div className="wsp-empty">
      <span className="wsp-empty-tip">选择一个会话开始</span>
      <Dropdown
        label="选择会话…"
        items={sessions.map((s) => ({ key: s.id, label: s.title || '未命名会话' }))}
        minWidth={200}
        emptyText="还没有会话"
        ariaLabel="选择会话"
        onSelect={onPick}
      />
    </div>
  );
}
