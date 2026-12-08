import { Virtualizer } from 'virtua';
import type { SessionRow } from '../../lib/ipc';
import { whenLabel } from '../../components/sidebar/utils';

/** 超过该数量改用虚拟列表,避免大归档一次挂载全部行。 */
export const VIRTUAL_THRESHOLD = 60;
const ROW_HEIGHT = 64;

function SessionRowItem({
  item,
  projectName,
  batch,
  checked,
  onToggle,
  onOpen,
  onRestore,
  onDelete,
}: {
  item: SessionRow;
  projectName: string;
  batch: boolean;
  checked: boolean;
  onToggle: () => void;
  onOpen: () => void;
  onRestore: () => void;
  onDelete: () => void;
}) {
  const title = item.title || '未命名会话';
  return (
    <div className="arc-row">
      {batch && (
        <input
          type="checkbox"
          className="arc-check"
          checked={checked}
          onChange={onToggle}
          aria-label={`选择会话 ${title}`}
        />
      )}
      <button type="button" className="arc-row-title" title="打开会话" onClick={onOpen}>
        {title}
      </button>
      {projectName && (
        <span className="arc-row-project" title={projectName}>
          {projectName}
        </span>
      )}
      <span className="arc-row-time">{whenLabel(item.updated)}</span>
      <div className="arc-row-actions">
        <button type="button" className="arc-btn" onClick={onRestore}>
          恢复
        </button>
        <button type="button" className="arc-btn danger" onClick={onDelete}>
          删除
        </button>
      </div>
    </div>
  );
}

export function ArchiveSessionList({
  items,
  projectNames,
  batch,
  selected,
  onToggle,
  onOpen,
  onRestore,
  onDelete,
}: {
  items: SessionRow[];
  projectNames: Record<string, string>;
  batch: boolean;
  selected: ReadonlySet<string>;
  onToggle: (id: string) => void;
  onOpen: (id: string) => void;
  onRestore: (id: string) => void;
  onDelete: (id: string, title: string) => void;
}) {
  const render = (item: SessionRow) => (
    <SessionRowItem
      key={item.id}
      item={item}
      projectName={item.project_id ? (projectNames[item.project_id] ?? '') : ''}
      batch={batch}
      checked={selected.has(item.id)}
      onToggle={() => onToggle(item.id)}
      onOpen={() => onOpen(item.id)}
      onRestore={() => onRestore(item.id)}
      onDelete={() => onDelete(item.id, item.title)}
    />
  );

  if (items.length <= VIRTUAL_THRESHOLD) {
    return <div className="arc-list">{items.map(render)}</div>;
  }
  return (
    <div className="arc-list arc-list-virtual">
      <Virtualizer data={items} itemSize={ROW_HEIGHT} shift={false}>
        {render}
      </Virtualizer>
    </div>
  );
}
