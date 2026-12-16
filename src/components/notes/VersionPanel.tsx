import { useCallback, useEffect, useState } from 'react';
import * as ipc from '../../lib/ipc';
import { fmtDateTime } from '../../lib/time';
import { IconRefresh, IconTrash, IconX } from '../icons';

/** 版本历史面板:笔记与文本产物的快照列表 / 行级 diff / 恢复。 */

export interface VersionPanelProps {
  kind: 'note' | 'deliverable';
  docId: string;
  /** 源文件绝对路径(由后端校验是否在数据目录/工作区内) */
  path: string;
  label: string;
  sessionId?: string;
  onClose: () => void;
  /** 恢复成功后通知调用方重新读盘 */
  onRestored?: () => void;
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

function errText(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

export function VersionPanel({
  kind,
  docId,
  path,
  label,
  sessionId,
  onClose,
  onRestored,
}: VersionPanelProps) {
  const [versions, setVersions] = useState<ipc.VersionMeta[]>([]);
  const [selected, setSelected] = useState<number | null>(null);
  const [diff, setDiff] = useState<ipc.VersionDiff | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [pendingRestore, setPendingRestore] = useState<number | null>(null);
  const [pendingDelete, setPendingDelete] = useState<number | null>(null);

  const refresh = useCallback(async () => {
    try {
      setVersions(await ipc.docVersionList(kind, docId));
    } catch (e) {
      setError(errText(e));
    }
  }, [kind, docId]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const selectVersion = useCallback(
    async (version: ipc.VersionMeta, index: number) => {
      setBusy('diff');
      setError(null);
      setPendingRestore(null);
      setSelected(version.id);
      try {
        const base = versions[index + 1]?.id ?? null;
        setDiff(await ipc.docVersionDiff(version.id, base));
      } catch (e) {
        setDiff(null);
        setError(errText(e));
      } finally {
        setBusy(null);
      }
    },
    [versions],
  );

  const snapshotNow = useCallback(async () => {
    setBusy('snap');
    setError(null);
    setMessage(null);
    try {
      await ipc.docVersionSnapshot({
        kind,
        docId,
        path,
        label,
        sessionId,
      });
      setMessage('已保存当前文件版本(未保存的编辑不会进入快照)');
      await refresh();
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(null);
    }
  }, [kind, docId, path, label, sessionId, refresh]);

  const restore = useCallback(
    async (versionId: number) => {
      setBusy('restore');
      setError(null);
      setMessage(null);
      try {
        const report = await ipc.docVersionRestore(versionId, sessionId);
        setPendingRestore(null);
        setMessage(report.snapshot_id ? '已恢复;恢复前的当前内容已自动保存为最新版本' : '已恢复');
        setSelected(null);
        setDiff(null);
        await refresh();
        onRestored?.();
      } catch (e) {
        setError(errText(e));
      } finally {
        setBusy(null);
      }
    },
    [sessionId, refresh, onRestored],
  );

  const remove = useCallback(
    async (versionId: number) => {
      setBusy('delete');
      setError(null);
      try {
        await ipc.docVersionDelete(versionId);
        setPendingDelete(null);
        if (selected === versionId) {
          setSelected(null);
          setDiff(null);
        }
        await refresh();
        setMessage('已删除该版本');
      } catch (e) {
        setError(errText(e));
      } finally {
        setBusy(null);
      }
    },
    [selected, refresh],
  );

  return (
    <div
      className="att-modal-mask"
      role="presentation"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="att-modal docver-modal" role="dialog" aria-modal="true" aria-label="版本历史">
        <div className="att-modal-head">
          <span className="t">版本历史</span>
          <span className="att-modal-sub">{label || docId}</span>
          <button onClick={onClose} title="关闭">
            <IconX size={14} />
          </button>
        </div>
        <div className="att-modal-body docver-body">
          <div className="docver-toolbar">
            <button className="btn xs" disabled={!!busy} onClick={() => void snapshotNow()}>
              {busy === 'snap' ? '保存中…' : '保存当前版本'}
            </button>
            <button className="btn xs" disabled={!!busy} onClick={() => void refresh()}>
              <IconRefresh size={12} /> 刷新
            </button>
            <span className="sp" />
            <span className="docver-hint">快照读取磁盘文件;编辑未保存时请先保存。</span>
          </div>

          {error && (
            <div className="dwb-err" role="alert">
              {error}
            </div>
          )}
          {message && <div className="set-hint">{message}</div>}
          <div className="docver-path" title={path}>
            {path}
          </div>

          {pendingDelete !== null && (
            <div className="docver-confirm">
              <span>删除该版本?此操作不可撤销。</span>
              <button
                className="btn xs danger"
                disabled={busy === 'delete'}
                onClick={() => void remove(pendingDelete)}
              >
                确认删除
              </button>
              <button className="btn xs" onClick={() => setPendingDelete(null)}>
                取消
              </button>
            </div>
          )}

          <div className="docver-split">
            <ul className="docver-list">
              {versions.length === 0 && (
                <li className="docver-empty">还没有版本。点击「保存当前版本」生成第一份快照。</li>
              )}
              {versions.map((v, i) => (
                <li key={v.id} className={selected === v.id ? 'on' : ''}>
                  <button className="docver-item" onClick={() => void selectVersion(v, i)}>
                    <span className="docver-time">{fmtDateTime(v.created)}</span>
                    <span className="docver-note">{v.note || '手动快照'}</span>
                    <span className="docver-size">{formatSize(v.size)}</span>
                  </button>
                  <button
                    className="icon-btn"
                    title="删除此版本"
                    disabled={!!busy}
                    onClick={() => setPendingDelete(v.id)}
                  >
                    <IconTrash size={12} />
                  </button>
                </li>
              ))}
            </ul>

            <div className="docver-detail">
              {!diff ? (
                <div className="docver-placeholder">
                  {busy === 'diff' ? '正在计算差异…' : '选择左侧版本查看行级差异'}
                </div>
              ) : (
                <>
                  <div className="docver-diff-head">
                    <span className="docver-diff-vs">
                      {diff.base ? `对比 ${fmtDateTime(diff.base.created)}` : '对比当前文件'}
                    </span>
                    <span className="docver-add">+{diff.additions}</span>
                    <span className="docver-del">-{diff.deletions}</span>
                    <span className="sp" />
                    {pendingRestore === diff.version.id ? (
                      <span className="docver-inline-confirm">
                        恢复会覆盖当前文件;系统会先自动保存当前内容。
                        <button
                          className="btn xs primary"
                          disabled={busy === 'restore'}
                          onClick={() => void restore(diff.version.id)}
                        >
                          {busy === 'restore' ? '恢复中…' : '确认恢复'}
                        </button>
                        <button className="btn xs" onClick={() => setPendingRestore(null)}>
                          取消
                        </button>
                      </span>
                    ) : (
                      <button
                        className="btn xs"
                        disabled={!!busy}
                        onClick={() => setPendingRestore(diff.version.id)}
                      >
                        恢复到此版本
                      </button>
                    )}
                  </div>
                  {diff.truncated ? (
                    <div className="docver-placeholder">
                      {diff.note || '文件过大,无法显示行级差异;可仍执行恢复。'}
                    </div>
                  ) : diff.hunks.length === 0 ? (
                    <div className="docver-placeholder">与对比版本内容相同。</div>
                  ) : (
                    <div className="docver-hunks">
                      {diff.hunks.map((h) => (
                        <div key={h.id} className="docver-hunk">
                          <div className="docver-hunk-head">
                            @@ -{h.old_start},{h.old_lines} +{h.new_start},{h.new_lines} @@
                          </div>
                          {h.lines.map((line, idx) => (
                            <div
                              key={idx}
                              className={`docver-line ${
                                line.kind === '+' ? 'add' : line.kind === '-' ? 'del' : 'ctx'
                              }`}
                            >
                              <span className="no">{line.old_no ?? ''}</span>
                              <span className="no">{line.new_no ?? ''}</span>
                              <span className="mark">{line.kind}</span>
                              <span className="text">{line.text}</span>
                            </div>
                          ))}
                        </div>
                      ))}
                    </div>
                  )}
                </>
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
