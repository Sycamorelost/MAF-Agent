import type { AttachmentEntry } from '../../lib/ipc';
import type { SortDir, SortKey } from '../../lib/attachments/filter';
import { IconCheck, IconChevronDown } from '../../components/icons';
import { KIND_LABEL, KindIcon, delKey, fmtDate, fmtShortDate, fmtSize } from './shared';

interface Props {
  entries: AttachmentEntry[];
  selectedKey: string | null;
  batchMode: boolean;
  selectedKeys: Set<string>;
  sort: { key: SortKey; dir: SortDir };
  onSort: (key: SortKey) => void;
  onSelect: (e: AttachmentEntry) => void;
  onPreview: (e: AttachmentEntry) => void;
  onToggleSelect: (e: AttachmentEntry) => void;
}

const COLUMNS: Array<{ key: SortKey; label: string; className?: string }> = [
  { key: 'name', label: '名称' },
  { key: 'time', label: '时间', className: 'is-time' },
  { key: 'size', label: '大小', className: 'is-num' },
  { key: 'chunks', label: '块数', className: 'is-num' },
  { key: 'refs', label: '引用', className: 'is-num' },
];

function SortHead({
  column,
  sort,
  onSort,
}: {
  column: { key: SortKey; label: string; className?: string };
  sort: { key: SortKey; dir: SortDir };
  onSort: (key: SortKey) => void;
}) {
  return (
    <th className={column.className}>
      <button
        type="button"
        className={`ac-sort${sort.key === column.key ? ' is-on' : ''}`}
        onClick={() => onSort(column.key)}
        title={`按${column.label}排序`}
      >
        {column.label}
        {sort.key === column.key && (
          <span className={`ac-sort-arrow${sort.dir === 'asc' ? ' is-asc' : ''}`}>
            <IconChevronDown size={10} />
          </span>
        )}
      </button>
    </th>
  );
}

/** 附件中心表格视图:单击选中并看元数据,双击打开完整预览。 */
export function FileTable({
  entries,
  selectedKey,
  batchMode,
  selectedKeys,
  sort,
  onSort,
  onSelect,
  onPreview,
  onToggleSelect,
}: Props) {
  const name = COLUMNS[0];
  const time = COLUMNS[1];
  const size = COLUMNS[2];
  const chunks = COLUMNS[3];
  const refs = COLUMNS[4];
  return (
    <div className="ac-table-wrap">
      <table className="ac-table">
        <thead>
          <tr>
            {batchMode && <th className="ac-check-col" aria-label="选择" />}
            <SortHead column={name} sort={sort} onSort={onSort} />
            <th>会话</th>
            <th>类型</th>
            <SortHead column={time} sort={sort} onSort={onSort} />
            <SortHead column={size} sort={sort} onSort={onSort} />
            <SortHead column={chunks} sort={sort} onSort={onSort} />
            <SortHead column={refs} sort={sort} onSort={onSort} />
          </tr>
        </thead>
        <tbody>
          {entries.map((e) => {
            const key = delKey(e);
            const on = key === selectedKey;
            const checked = selectedKeys.has(key);
            return (
              <tr
                key={key}
                className={`${on ? 'is-on' : ''}${checked ? ' is-picked' : ''}${e.available ? '' : ' is-off'}`}
                onClick={() => (batchMode ? onToggleSelect(e) : onSelect(e))}
                onDoubleClick={() => onPreview(e)}
                tabIndex={0}
                onKeyDown={(ev) => {
                  if (ev.key === 'Enter') onSelect(e);
                  if (ev.key === ' ') {
                    ev.preventDefault();
                    onToggleSelect(e);
                  }
                }}
                title={e.meta.summary ?? e.meta.name}
              >
                {batchMode && (
                  <td className="ac-check-col">
                    <span className={`ac-check${checked ? ' is-on' : ''}`}>
                      {checked && <IconCheck size={11} strokeWidth={2} />}
                    </span>
                  </td>
                )}
                <td className="ac-name-cell">
                  <span className="ac-kind"><KindIcon kind={e.meta.kind} size={14} /></span>
                  <span className="ac-name">{e.meta.name}</span>
                  {!e.available && <span className="ac-chip is-warn">文件丢失</span>}
                  {e.available && (e.meta.chunk_count ?? 0) === 0
                    && e.meta.kind !== 'image' && !!e.meta.extract_note && (
                    <span className="ac-chip is-warn" title={e.meta.extract_note}>未解析</span>
                  )}
                </td>
                <td className="ac-session-cell" title={e.session_title}>{e.session_title || '—'}</td>
                <td>{KIND_LABEL[e.meta.kind]}</td>
                <td className="is-time" title={fmtDate(e.created)}>{fmtShortDate(e.created)}</td>
                <td className="is-num">{fmtSize(e.meta.size)}</td>
                <td className="is-num">{e.meta.chunk_count ?? '—'}</td>
                <td className="is-num">{e.reference_count}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
