import { useRef } from 'react';
import type { SessionRow } from '../../lib/ipc';
import { whenLabel } from './utils';

/** Sidebar 单行会话项(含内联重命名 + 多选勾选框) */
interface Props {
  activeId: string | undefined;
  session: SessionRow;
  indentClass: string;
  editingId: string | null;
  editingText: string;
  onNavigate: (id: string) => void;
  onStartRename: (s: SessionRow) => void;
  onEditingTextChange: (t: string) => void;
  onCommitRename: () => void;
  onCancelRename: () => void;
  onContextMenu: (e: React.MouseEvent, s: SessionRow) => void;
  /** 多选模式:点击改为切换选中,不再跳转/重命名 */
  selectMode?: boolean;
  selected?: boolean;
  onToggleSelect?: (id: string) => void;
}

export function SessionRowItem({
  activeId,
  session,
  indentClass,
  editingId,
  editingText,
  onNavigate,
  onStartRename,
  onEditingTextChange,
  onCommitRename,
  onCancelRename,
  onContextMenu,
  selectMode = false,
  selected = false,
  onToggleSelect,
}: Props) {
  const inputRef = useRef<HTMLInputElement>(null);
  const isActive = session.id === activeId;
  const isEditing = editingId === session.id;
  /** 指针拖拽状态:超过阈值后向工作区广播会话拖拽(用于拖入分屏) */
  const dragRef = useRef<{ x: number; y: number; active: boolean } | null>(null);
  const suppressClick = useRef(false);

  const onClick = () => {
    if (isEditing) return;
    if (suppressClick.current) return;
    if (selectMode) onToggleSelect?.(session.id);
    else onNavigate(session.id);
  };

  const onPointerDown = (e: React.PointerEvent) => {
    if (e.button !== 0 || isEditing || selectMode) return;
    const startX = e.clientX;
    const startY = e.clientY;
    dragRef.current = { x: startX, y: startY, active: false };
    const onMove = (ev: PointerEvent) => {
      const d = dragRef.current;
      if (!d) return;
      if (!d.active && Math.hypot(ev.clientX - startX, ev.clientY - startY) < 5) return;
      d.active = true;
      document.body.classList.add('is-session-dragging');
      window.dispatchEvent(
        new CustomEvent('session-drag-move', {
          detail: { sessionId: session.id, title: session.title, x: ev.clientX, y: ev.clientY },
        }),
      );
    };
    const onUp = (ev: PointerEvent) => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      document.body.classList.remove('is-session-dragging');
      const active = dragRef.current?.active ?? false;
      dragRef.current = null;
      if (!active) return;
      suppressClick.current = true;
      window.setTimeout(() => {
        suppressClick.current = false;
      }, 0);
      window.dispatchEvent(
        new CustomEvent('session-drag-end', {
          detail: { sessionId: session.id, title: session.title, x: ev.clientX, y: ev.clientY },
        }),
      );
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  };

  return (
    <div
      className={`side-item ${indentClass}${isActive && !selectMode ? ' on' : ''}${selected ? ' picked' : ''}${session.archived ? ' archived' : ''}`}
      onClick={onClick}
      onPointerDown={onPointerDown}
      onDoubleClick={() => !selectMode && onStartRename(session)}
      onContextMenu={(e) => onContextMenu(e, session)}
      title={
        selectMode
          ? `${session.title}\n点击切换选中`
          : `${session.title}\n双击重命名 · 右键菜单`
      }
    >
      {selectMode && (
        <span className={`side-check${selected ? ' on' : ''}`} aria-hidden="true">
          {selected && '✓'}
        </span>
      )}
      {isEditing ? (
        <input
          ref={inputRef}
          className="side-rename"
          value={editingText}
          autoFocus
          onFocus={(e) => e.target.select()}
          onChange={(e) => onEditingTextChange(e.target.value)}
          onBlur={onCommitRename}
          onKeyDown={(e) => {
            if (e.key === 'Enter') onCommitRename();
            if (e.key === 'Escape') onCancelRename();
          }}
          onClick={(e) => e.stopPropagation()}
        />
      ) : (
        <>
          <span className="txt">{session.title || '未命名会话'}</span>
          <span className="when">{whenLabel(session.updated)}</span>
        </>
      )}
    </div>
  );
}
