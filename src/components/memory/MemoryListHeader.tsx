import type { MemoryEntry } from '../../lib/ipc';
import { IconSearch } from '../icons';

interface Props {
  query: string;
  resultCount: number;
  candidates: MemoryEntry[];
  onQuery: (q: string) => void;
  onSelect: (e: MemoryEntry) => void;
  onAccept: (e: MemoryEntry) => void;
  onReject: (e: MemoryEntry) => void;
  onSettleAll: (status: 'active' | 'rejected') => void;
}

/** 记忆中栏头部:搜索框 + 候选收件箱(批量接受 / 拒绝)。 */
export function MemoryListHeader({
  query, resultCount, candidates, onQuery, onSelect, onAccept, onReject, onSettleAll,
}: Props) {
  return (
    <>
      <div className="mc-search">
        <IconSearch size={14} />
        <input
          value={query}
          aria-label="搜索记忆标题或正文"
          placeholder="搜索标题或正文"
          onChange={(e) => onQuery(e.target.value)}
          onKeyDown={(e) => { if (e.key === 'Escape') onQuery(''); }}
        />
        {query && (
          <>
            <span className="mc-search-count">{resultCount} 条</span>
            <button
              type="button"
              className="mc-search-clear"
              aria-label="清除搜索"
              onClick={() => onQuery('')}
            >
              ×
            </button>
          </>
        )}
      </div>

      {candidates.length > 0 && (
        <section className="mc-inbox">
          <div className="mc-group-head mc-inbox-head">
            <span>待确认</span>
            <span className="mc-count">{candidates.length}</span>
            <span className="sp" />
            <button type="button" className="btn ghost" onClick={() => onSettleAll('active')}>
              全部接受
            </button>
            <button type="button" className="btn ghost" onClick={() => onSettleAll('rejected')}>
              全部拒绝
            </button>
          </div>
          {candidates.map((e) => (
            <div key={e.id} className="mc-cand">
              <button type="button" className="mc-row-main" onClick={() => onSelect(e)}>
                <span className="mc-row-title">{e.title || '(无标题)'}</span>
                <span className="mc-row-body">{e.content.replace(/\s+/g, ' ').slice(0, 120)}</span>
              </button>
              <button type="button" className="btn ghost" onClick={() => onAccept(e)}>接受</button>
              <button type="button" className="btn ghost" onClick={() => onReject(e)}>拒绝</button>
            </div>
          ))}
        </section>
      )}
    </>
  );
}
