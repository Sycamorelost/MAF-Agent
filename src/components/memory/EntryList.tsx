import type { MemoryEntry, MemoryKind } from '../../lib/ipc';
import { IconPin } from '../icons';

export const KIND_LABEL: Record<MemoryKind, string> = {
  summary: '摘要',
  fact: '事实与结论',
  preference: '偏好与约束',
  decision: '决策',
  term: '术语',
  todo: '待办',
  doc: '文档摘要',
  material: '资料',
  custom: '自定义',
};

const KIND_ORDER: MemoryKind[] = [
  'summary', 'fact', 'decision', 'term', 'preference', 'todo', 'doc', 'material', 'custom',
];

interface Props {
  entries: MemoryEntry[];
  selectedId: number | null;
  onSelect: (entry: MemoryEntry) => void;
  onTogglePin: (entry: MemoryEntry) => void;
  emptyText?: string;
  /** 相似条目提示:A2 只做提示,合并与否由用户判断。 */
  similar?: Record<number, string[]>;
}

/** 条目列表:按 kind 分组,组内 pinned 在前;不显示彩色标签,只用字重/灰度分层。 */
export function EntryList({ entries, selectedId, onSelect, onTogglePin, emptyText, similar }: Props) {
  if (entries.length === 0) {
    return <div className="mc-empty">{emptyText ?? '这个作用域还没有记忆'}</div>;
  }
  const groups = KIND_ORDER.map((kind) => ({
    kind,
    items: entries.filter((e) => e.kind === kind),
  })).filter((g) => g.items.length > 0);

  return (
    <div className="mc-list">
      {groups.map((g) => (
        <section key={g.kind} className="mc-group">
          <div className="mc-group-head">
            <span>{KIND_LABEL[g.kind]}</span>
            <span className="mc-count">{g.items.length}</span>
          </div>
          {g.items.map((e) => (
            <div
              key={e.id}
              className={`mc-row${selectedId === e.id ? ' on' : ''}${e.pinned ? ' pinned' : ''}`}
            >
              <button
                type="button"
                className={`mc-pin${e.pinned ? ' on' : ''}`}
                aria-label={e.pinned ? '取消锁定' : '锁定后注入不裁剪'}
                title={e.pinned ? '取消锁定' : '锁定后注入不裁剪'}
                onClick={() => onTogglePin(e)}
              >
                <IconPin size={13} />
              </button>
              <button
                type="button"
                className="mc-row-main"
                aria-current={selectedId === e.id ? 'true' : undefined}
                onClick={() => onSelect(e)}
              >
                <span className="mc-row-title">
                  {e.title || '(无标题)'}
                  {e.status === 'candidate' && <span className="mc-flag">候选</span>}
                  {e.status === 'archived' && <span className="mc-flag">已归档</span>}
                  {similar?.[e.id]?.length ? (
                    <span
                      className="mc-flag"
                      title={`与其他条目高度重合,可考虑合并:${similar[e.id].join('、')}`}
                    >
                      相似
                    </span>
                  ) : null}
                </span>
                <span className="mc-row-body">{e.content.replace(/\s+/g, ' ').slice(0, 120)}</span>
              </button>
              <span className="mc-row-src">{e.source}</span>
            </div>
          ))}
        </section>
      ))}
    </div>
  );
}
