//! 附件中心卡片视图:按会话分组的卡片网格(批量选择 / 配额 / 卡片操作)。

import type { AttachmentEntry } from '../../lib/ipc';
import { quotaLabel, quotaTone, type QuotaUsage } from '../../lib/attachmentQuota';
import { IconChat, IconCheck } from '../../components/icons';
import type { QuotaConfig } from './useAttachmentsData';
import type { AttachmentGroup } from './shared';
import { delKey } from './shared';
import { AttachmentCard } from './AttachmentCard';

interface Props {
  groups: AttachmentGroup[];
  batchMode: boolean;
  selected: Set<string>;
  imgUrls: Record<string, string>;
  quota: QuotaConfig;
  usageMap: Map<string, QuotaUsage>;
  confirmDel: string | null;
  retrying: Set<string>;
  inserting: string | null;
  groupAllSelected: (items: AttachmentEntry[]) => boolean;
  onToggleGroup: (items: AttachmentEntry[]) => void;
  onToggleSelect: (e: AttachmentEntry) => void;
  onPreview: (e: AttachmentEntry) => void;
  onInsert: (e: AttachmentEntry) => void;
  onLocate: (e: AttachmentEntry) => void;
  onDelete: (e: AttachmentEntry) => void;
  onRetry: (e: AttachmentEntry) => void;
  onOpenSession: (sessionId: string) => void;
}

export function AttachmentGroups({
  groups,
  batchMode,
  selected,
  imgUrls,
  quota,
  usageMap,
  confirmDel,
  retrying,
  inserting,
  groupAllSelected,
  onToggleGroup,
  onToggleSelect,
  onPreview,
  onInsert,
  onLocate,
  onDelete,
  onRetry,
  onOpenSession,
}: Props) {
  return (
    <div className="att-body">
      {groups.map((g) => {
        const usage = usageMap.get(g.sessionId) ?? { files: 0, bytes: 0 };
        const tone = quotaTone(usage, quota.maxFiles, quota.maxMb);
        const allSelected = groupAllSelected(g.items);
        return (
          <div key={g.sessionId} className="att-group">
            <div className="att-group-head">
              {batchMode && (
                <button
                  className={`att-select small${allSelected ? ' on' : ''}`}
                  title={allSelected ? '取消本组选择' : '选择本组全部'}
                  onClick={() => onToggleGroup(g.items)}
                >
                  {allSelected && <IconCheck size={11} strokeWidth={2} />}
                </button>
              )}
              <button
                className="att-group-title"
                onClick={() => onOpenSession(g.sessionId)}
                title="打开会话"
              >
                <IconChat size={14} />
                <span className="t">{g.title}</span>
                <span className="n">{g.items.length}</span>
              </button>
              <span
                className={`att-quota-chip ${tone}`}
                title="本会话附件配额(可在设置 · 存储位置 · 附件中调整)"
              >
                {quotaLabel(usage, quota.maxFiles, quota.maxMb)}
              </span>
            </div>
            <div className="att-grid">
              {g.items.map((e) => (
                <AttachmentCard
                  key={delKey(e)}
                  entry={e}
                  thumb={e.meta.kind === 'image' ? imgUrls[e.meta.path] : undefined}
                  selectMode={batchMode}
                  selected={selected.has(delKey(e))}
                  confirming={confirmDel === delKey(e)}
                  retrying={retrying.has(delKey(e))}
                  inserting={inserting === delKey(e)}
                  onPreview={onPreview}
                  onInsert={onInsert}
                  onLocate={onLocate}
                  onDelete={onDelete}
                  onToggleSelect={onToggleSelect}
                  onRetry={onRetry}
                />
              ))}
            </div>
          </div>
        );
      })}
    </div>
  );
}
