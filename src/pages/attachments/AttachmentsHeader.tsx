//! 附件中心顶部栏:搜索、会话筛选、类型筛选、视图切换、批量管理 / 拒绝记录入口。

import type { SessionOption } from '../../lib/attachments/filter';
import { KIND_FILTERS } from './shared';
import { Dropdown } from '../../components/Dropdown';
import { IconCheck, IconInfo, IconSearch, IconTrash, IconX } from '../../components/icons';
import type { Kind } from './shared';

export interface AttachmentsHeaderProps {
  q: string;
  onQuery: (v: string) => void;
  kind: 'all' | Kind;
  onKind: (k: 'all' | Kind) => void;
  sessionId: string;
  onSession: (id: string) => void;
  sessions: SessionOption[];
  view: 'table' | 'card';
  onView: (v: 'table' | 'card') => void;
  batchMode: boolean;
  selectedCount: number;
  shownCount: number;
  rejectTotal: number;
  deleting: boolean;
  onToggleBatch: () => void;
  onSelectAll: () => void;
  onClearSelect: () => void;
  onDeleteSelected: () => void;
  onOpenRejects: () => void;
}

export function AttachmentsHeader({
  q,
  onQuery,
  kind,
  onKind,
  sessionId,
  onSession,
  sessions,
  view,
  onView,
  batchMode,
  selectedCount,
  shownCount,
  rejectTotal,
  deleting,
  onToggleBatch,
  onSelectAll,
  onClearSelect,
  onDeleteSelected,
  onOpenRejects,
}: AttachmentsHeaderProps) {
  const kindLabel = KIND_FILTERS.find((f) => f.key === kind)?.label ?? '全部';
  const sessionLabel = sessionId === 'all'
    ? '全部会话'
    : (sessions.find((s) => s.id === sessionId)?.title ?? '全部会话');

  return (
    <>
      <div className="att-head">
        <span className="att-title">附件中心</span>
        <div className="att-search">
          <IconSearch size={14} />
          <input
            value={q}
            onChange={(e) => onQuery(e.target.value)}
            placeholder="按文件名搜索…"
            spellCheck={false}
          />
          {q && (
            <button className="icon-btn" title="清空搜索" onClick={() => onQuery('')}>
              <IconX size={12} />
            </button>
          )}
        </div>
        <Dropdown
          label={`会话：${sessionLabel}`}
          title="按会话筛选"
          ariaLabel="按会话筛选"
          minWidth={200}
          items={[
            { key: 'all', label: '全部会话', checked: sessionId === 'all' },
            ...sessions.map((s) => ({
              key: s.id,
              label: s.title,
              hint: `${s.count} 个文件`,
              checked: sessionId === s.id,
            })),
          ]}
          onSelect={onSession}
        />
        <Dropdown
          label={`类型：${kindLabel}`}
          title="按文件类型筛选"
          ariaLabel="按文件类型筛选"
          minWidth={140}
          items={KIND_FILTERS.map((f) => ({ key: f.key, label: f.label, checked: kind === f.key }))}
          onSelect={(key) => onKind(key as 'all' | Kind)}
        />
        <div className="att-view" role="group" aria-label="视图">
          <button
            type="button"
            className={`att-kind${view === 'table' ? ' active' : ''}`}
            onClick={() => onView('table')}
          >
            列表
          </button>
          <button
            type="button"
            className={`att-kind${view === 'card' ? ' active' : ''}`}
            onClick={() => onView('card')}
          >
            卡片
          </button>
        </div>
        <div className="att-actions">
          <button
            className={`att-btn${batchMode ? ' active' : ''}`}
            onClick={onToggleBatch}
            title={batchMode ? '退出批量管理' : '批量选择并清理附件'}
          >
            {batchMode ? <IconCheck size={13} /> : <IconTrash size={13} />}
            {batchMode ? '完成' : '批量管理'}
          </button>
          <button className="att-btn" onClick={onOpenRejects} title="查看被拒绝的导入记录">
            <IconInfo size={13} />
            拒绝记录
            {rejectTotal > 0 && (
              <span className="att-badge">{rejectTotal > 99 ? '99+' : rejectTotal}</span>
            )}
          </button>
        </div>
      </div>
      {batchMode && (
        <div className="att-batch-bar">
          <span className="att-batch-count">已选 {selectedCount} 个</span>
          <button className="att-link" onClick={onSelectAll} disabled={shownCount === 0}>
            全选当前筛选({shownCount})
          </button>
          <button className="att-link" onClick={onClearSelect} disabled={selectedCount === 0}>
            取消选择
          </button>
          <span className="sp" />
          <button
            className="att-btn danger"
            disabled={selectedCount === 0 || deleting}
            onClick={onDeleteSelected}
          >
            <IconTrash size={13} />
            {deleting ? '清理中…' : `删除所选(${selectedCount})`}
          </button>
        </div>
      )}
    </>
  );
}
