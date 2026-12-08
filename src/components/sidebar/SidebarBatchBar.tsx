import { useState } from 'react';
import { ContextMenu } from '../ContextMenu';
import {
  IconArchive,
  IconChevronDown,
  IconFolder,
  IconFolderOpen,
  IconRestore,
  IconTrash,
  IconX,
} from '../icons';
import type { ProjectRow } from '../../lib/ipc';
import type { SelectApi } from './types';

interface Props {
  sel: SelectApi;
  count: number;
  /** 选中项中未归档 / 已归档的数量(决定展示「归档」或「恢复」) */
  activeCount: number;
  archivedCount: number;
  projects: ProjectRow[];
  /** 当前可全选的会话 id 集合 */
  allIds: string[];
  onArchive: () => void;
  onRestore: () => void;
  onMove: (projectId: string | null) => void;
  onRemove: () => void;
}

/**
 * 多选模式顶部的批量操作栏。
 * 归档 / 恢复按选中项构成显示;「移入文件夹」用二级菜单选择目标项目。
 */
export function SidebarBatchBar({
  sel,
  count,
  activeCount,
  archivedCount,
  projects,
  allIds,
  onArchive,
  onRestore,
  onMove,
  onRemove,
}: Props) {
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const allSelected = allIds.length > 0 && count === allIds.length;

  return (
    <section className="side-batch" aria-label="批量操作">
      <div className="side-batch-head">
        <div className="side-batch-heading">
          <span className="side-batch-eyebrow">多选模式</span>
          <strong className="side-batch-count" aria-live="polite" aria-atomic="true">
            已选择 {count} 项
          </strong>
        </div>
        <button
          type="button"
          className="icon-btn side-batch-close"
          title="退出多选"
          aria-label="退出多选"
          onClick={sel.end}
        >
          <IconX size={15} />
        </button>
      </div>

      <div className="side-batch-select-row">
        <button
          type="button"
          className={`side-batch-select-all${allSelected ? ' on' : ''}`}
          disabled={allIds.length === 0}
          aria-pressed={allSelected}
          onClick={() => sel.toggleAll(allIds)}
        >
          {allSelected ? '取消全选' : '全选'}
        </button>
        <span className="side-batch-total">共 {allIds.length} 个会话</span>
      </div>

      <div className="side-batch-actions">
        {activeCount > 0 && (
          <button
            type="button"
            className="btn side-batch-action"
            title={`归档 ${activeCount} 个未归档会话`}
            onClick={onArchive}
          >
            <IconArchive size={15} />
            <span className="side-batch-action-label">归档</span>
            <span className="side-batch-action-count">{activeCount}</span>
          </button>
        )}
        {archivedCount > 0 && (
          <button
            type="button"
            className="btn side-batch-action"
            title={`恢复 ${archivedCount} 个已归档会话`}
            onClick={onRestore}
          >
            <IconRestore size={15} />
            <span className="side-batch-action-label">恢复</span>
            <span className="side-batch-action-count">{archivedCount}</span>
          </button>
        )}
        <button
          type="button"
          className="btn side-batch-action"
          disabled={count === 0}
          title="移动到项目或未分类"
          aria-haspopup="menu"
          aria-expanded={menu !== null}
          onClick={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            setMenu({ x: r.left, y: r.bottom + 4 });
          }}
        >
          <IconFolderOpen size={15} />
          <span className="side-batch-action-label">移动到</span>
          <IconChevronDown size={12} className="side-batch-action-chevron" />
        </button>
        <button
          type="button"
          className="btn side-batch-action danger"
          disabled={count === 0}
          title="删除选中的会话"
          onClick={onRemove}
        >
          <IconTrash size={15} />
          <span className="side-batch-action-label">删除</span>
        </button>
      </div>

      {menu && (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          onClose={() => setMenu(null)}
          items={[
            {
              key: 'all',
              label: '全部会话(未分类)',
              icon: <IconFolderOpen size={14} />,
              onClick: () => onMove(null),
            },
            ...projects.map((p) => ({
              key: `m-${p.id}`,
              label: p.name || '(未命名项目)',
              title: p.name || '(未命名项目)',
              icon: <IconFolder size={14} />,
              onClick: () => onMove(p.id),
            })),
          ]}
        />
      )}
    </section>
  );
}
