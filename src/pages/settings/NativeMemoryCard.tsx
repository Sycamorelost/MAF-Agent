import { useCallback, useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import * as ipc from '../../lib/ipc';
import type { MemoryEntry } from '../../lib/ipc';
import { IconChevronRight } from '../../components/icons';
import { useSessionsStore } from '../../stores/sessions';
import { EntryList } from '../../components/memory/EntryList';

/**
 * 记忆管理 · 原生记忆卡。
 * 统一记忆后 memory.md 只是渲染副本;此处给会话级条目只读预览,编辑统一去记忆中心。
 */
export function NativeMemoryCard() {
  const nav = useNavigate();
  const sessions = useSessionsStore((s) => s.sessions);
  const refresh = useSessionsStore((s) => s.refresh);
  const [selected, setSelected] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  const [entries, setEntries] = useState<MemoryEntry[]>([]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(() => {
    if (sessions.length === 0) {
      if (selected) setSelected(null);
      return;
    }
    if (!selected || !sessions.some((s) => s.id === selected)) {
      setSelected(sessions[0].id);
    }
  }, [sessions, selected]);

  const load = useCallback(async () => {
    if (!selected) {
      setEntries([]);
      return;
    }
    try {
      setEntries(await ipc.memoryEntriesList({ scope: 'session', ownerId: selected }));
    } catch {
      setEntries([]);
    }
  }, [selected]);

  useEffect(() => {
    if (open) void load();
  }, [open, load]);

  return (
    <div className="set-card">
      <button
        type="button"
        className={`set-card-h set-card-toggle${open ? ' open' : ''}`}
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
      >
        <IconChevronRight size={14} className={`set-toggle-arrow${open ? ' open' : ''}`} />
        会话记忆(结构化条目)
        <span className="st">{sessions.length} 个会话</span>
      </button>

      {open && (
        <div className="set-card-b">
          <p className="set-desc" style={{ marginTop: 0 }}>
            记忆以条目为事实源,自动渲染为 memory.md;可锁定、追溯来源、查看版本。编辑请在记忆中心进行。
          </p>
          {sessions.length === 0 ? (
            <div className="set-hint">还没有会话,先去对话页聊一句吧</div>
          ) : (
            <>
              <select
                className="pg-field"
                value={selected ?? ''}
                onChange={(e) => setSelected(e.target.value || null)}
              >
                {sessions.map((s) => (
                  <option key={s.id} value={s.id}>
                    {(s.title || '(未命名会话)') + ` · v${s.memory_version}`}
                  </option>
                ))}
              </select>
              <div style={{ marginTop: 'var(--space-2)' }}>
                <EntryList
                  entries={entries}
                  selectedId={null}
                  onSelect={() => undefined}
                  onTogglePin={(e) => {
                    void ipc.memoryEntryUpdate({ id: e.id, pinned: !e.pinned }).then(load);
                  }}
                  emptyText="该会话还没有记忆条目"
                />
              </div>
              <div style={{ display: 'flex', justifyContent: 'flex-end', marginTop: 'var(--space-2)' }}>
                <button
                  type="button"
                  className="btn ghost"
                  onClick={() => nav(`/memory?tab=session&session=${selected ?? ''}`)}
                >
                  在记忆中心编辑
                </button>
              </div>
            </>
          )}
        </div>
      )}
    </div>
  );
}
