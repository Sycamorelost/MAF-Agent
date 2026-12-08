import { useEffect, useState } from 'react';
import * as ipc from '../../lib/ipc';
import type { MemoryEntry, MemoryEntryVersion, MemoryKind } from '../../lib/ipc';
import { uiConfirm } from '../confirmService';
import { KIND_LABEL } from './EntryList';
import { VersionDiff } from './VersionDiff';

const KINDS = Object.keys(KIND_LABEL) as MemoryKind[];

interface Props {
  entry: MemoryEntry;
  /** 会话视图所属项目(用于「提升到项目」) */
  projectId?: string | null;
  /** 外部编辑冲突:磁盘内容已变化且本地有未保存修改 */
  conflict?: boolean;
  onReload?: () => void;
  onSaved: (entry: MemoryEntry) => void;
  onDeleted: () => void;
  onOpenSession?: (sessionId: string) => void;
}

/** 条目详情/编辑:标题、类型、正文、锁定、状态流转、提升、版本与删除。 */
export function EntryEditor({
  entry, projectId, conflict, onReload, onSaved, onDeleted, onOpenSession,
}: Props) {
  const [title, setTitle] = useState(entry.title);
  const [content, setContent] = useState(entry.content);
  const [kind, setKind] = useState<MemoryKind>(entry.kind);
  const [pinned, setPinned] = useState(entry.pinned);
  const [saving, setSaving] = useState(false);
  const [versions, setVersions] = useState<MemoryEntryVersion[] | null>(null);
  const [diffId, setDiffId] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setTitle(entry.title);
    setContent(entry.content);
    setKind(entry.kind);
    setPinned(entry.pinned);
    setVersions(null);
    setDiffId(null);
    setError(null);
  }, [entry.id, entry.updated, entry.title, entry.content, entry.kind, entry.pinned]);

  const dirty =
    title !== entry.title || content !== entry.content || kind !== entry.kind || pinned !== entry.pinned;

  const run = async (fn: () => Promise<MemoryEntry>) => {
    setSaving(true);
    setError(null);
    try {
      const next = await fn();
      onSaved(next);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setSaving(false);
    }
  };

  const save = () =>
    run(() => ipc.memoryEntryUpdate({ id: entry.id, title, content, kind, pinned }));

  const setStatus = (status: MemoryEntry['status']) =>
    run(() => ipc.memoryEntrySetStatus(entry.id, status));

  const promote = (scope: 'project' | 'global') =>
    run(() =>
      ipc.memoryEntryPromote(
        entry.id,
        scope,
        scope === 'project' ? (projectId ?? '') : '',
      ),
    );

  const remove = async () => {
    const ok = await uiConfirm({
      title: '删除记忆',
      message: `确认删除「${entry.title || entry.content.slice(0, 24)}」?条目版本会一并删除。`,
    });
    if (!ok) return;
    try {
      await ipc.memoryEntryDelete(entry.id);
      onDeleted();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const loadVersions = async () => {
    try {
      setVersions(await ipc.memoryEntryVersions(entry.id));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const sourceSession = entry.source_session;

  return (
    <div className="mc-editor">
      {conflict && (
        <div className="mc-conflict">
          <span>磁盘上的记忆已被外部修改;继续保存会覆盖外部版本(旧版仍保留在版本历史)。</span>
          <button type="button" className="btn ghost" onClick={onReload}>采用磁盘版本</button>
        </div>
      )}
      {error && <div className="mc-error">{error}</div>}

      <div className="mc-editor-meta">
        <span className="mc-scope">{entry.scope === 'global' ? '全局' : entry.scope === 'project' ? '项目' : '会话'}</span>
        <span className="mc-src">
          {entry.source}
          {sourceSession && onOpenSession && (
            <button type="button" className="mc-link" onClick={() => onOpenSession(sourceSession)}>
              打开来源会话
            </button>
          )}
        </span>
      </div>

      <input
        className="mc-title-input"
        value={title}
        placeholder="标题(可空)"
        onChange={(e) => setTitle(e.target.value)}
      />

      <div className="mc-row-fields">
        <label>
          类型
          <select value={kind} onChange={(e) => setKind(e.target.value as MemoryKind)}>
            {KINDS.map((k) => <option key={k} value={k}>{KIND_LABEL[k]}</option>)}
          </select>
        </label>
        <label className="mc-check">
          <input type="checkbox" checked={pinned} onChange={(e) => setPinned(e.target.checked)} />
          锁定(注入不裁剪)
        </label>
      </div>

      <textarea
        className="mc-content-input"
        value={content}
        placeholder="记忆正文"
        onChange={(e) => setContent(e.target.value)}
      />

      <div className="mc-editor-actions">
        <button type="button" className="btn primary" disabled={!dirty || saving} onClick={() => void save()}>
          {saving ? '保存中…' : '保存'}
        </button>
        {entry.status === 'candidate' ? (
          <>
            <button type="button" className="btn ghost" onClick={() => void setStatus('active')}>接受</button>
            <button type="button" className="btn ghost" onClick={() => void setStatus('rejected')}>拒绝</button>
          </>
        ) : entry.status === 'active' ? (
          <button type="button" className="btn ghost" onClick={() => void setStatus('archived')}>归档</button>
        ) : (
          <button type="button" className="btn ghost" onClick={() => void setStatus('active')}>恢复</button>
        )}
        {entry.scope === 'session' && (
          <button
            type="button"
            className="btn ghost"
            disabled={!projectId}
            title={projectId ? '提升为项目记忆(项目内所有会话可见)' : '当前会话不属于任何项目'}
            onClick={() => void promote('project')}
          >
            提升到项目
          </button>
        )}
        {entry.scope !== 'global' && (
          <button type="button" className="btn ghost" onClick={() => void promote('global')}>提升到全局</button>
        )}
        <span className="sp" />
        <button type="button" className="btn ghost" onClick={() => void loadVersions()}>
          {versions ? '收起版本' : '历史版本'}
        </button>
        <button type="button" className="btn ghost danger" onClick={() => void remove()}>删除</button>
      </div>

      {versions && (
        <div className="mc-versions">
          {versions.length === 0 && <div className="mc-empty small">还没有历史版本</div>}
          {versions.map((v) => (
            <div key={v.id} className="mc-version-wrap">
              <div className="mc-version">
                <span className="mc-version-time">{v.created.replace('T', ' ').slice(0, 19)}</span>
                <span className="mc-version-note">{v.note}</span>
                <span className="mc-version-preview">{v.content.replace(/\s+/g, ' ').slice(0, 60)}</span>
                <button
                  type="button"
                  className="mc-link"
                  onClick={() => setDiffId((cur) => (cur === v.id ? null : v.id))}
                >
                  {diffId === v.id ? '收起对比' : '对比'}
                </button>
                <button
                  type="button"
                  className="mc-link"
                  onClick={() => void run(() => ipc.memoryEntryRollback(v.id))}
                >
                  回滚
                </button>
              </div>
              {diffId === v.id && (
                <VersionDiff
                  oldText={v.content}
                  newText={content}
                  oldLabel={`版本 ${v.created.replace('T', ' ').slice(0, 16)}`}
                  newLabel={dirty ? '当前编辑内容' : '当前内容'}
                />
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
