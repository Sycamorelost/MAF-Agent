//! D-04:逐 hunk 审阅(检查点快照 ↔ 当前文件)。
//!
//! 默认全部接受;勾选「拒绝」的 hunk 会还原为检查点内容,其余保留当前文件。
//! 每次写回都会备份,可一键撤销(重复撤销是幂等空操作)。

import { useCallback, useEffect, useState } from 'react';
import { hunkApply, hunkReview, hunkUndo, type Hunk, type HunkDiff } from '../../lib/ipc/hunks';
import '../../styles/review.css';

const errText = (e: unknown) => (e instanceof Error ? e.message : String(e));

const KIND_CLASS: Record<string, string> = { '+': 'add', '-': 'del', ' ': 'ctx' };

function allRejected(hunk: Hunk, rejected: string[]): boolean {
  return hunk.block_ids.length > 0 && hunk.block_ids.every((id) => rejected.includes(id));
}

export function HunkReview({
  checkpointId,
  path,
  onApplied,
}: {
  checkpointId: string;
  path: string;
  onApplied?: () => void;
}) {
  const [data, setData] = useState<HunkDiff | null>(null);
  const [rejected, setRejected] = useState<string[]>([]);
  const [message, setMessage] = useState<string | null>(null);
  const [logId, setLogId] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      setData(await hunkReview(checkpointId, path));
      setRejected([]);
    } catch (e) {
      setMessage(`读取差异失败:${errText(e)}`);
    }
  }, [checkpointId, path]);

  useEffect(() => {
    void load();
  }, [load]);

  const toggle = (hunk: Hunk) => {
    const on = allRejected(hunk, rejected);
    setRejected((prev) =>
      on ? prev.filter((id) => !hunk.block_ids.includes(id)) : [...new Set([...prev, ...hunk.block_ids])],
    );
  };

  const apply = async () => {
    setBusy(true);
    try {
      const r = await hunkApply(checkpointId, path, rejected);
      await load();
      setLogId(r.log_id);
      setMessage(
        r.written
          ? `已写回:接受 ${r.accepted} 个、拒绝 ${r.rejected} 个变更块`
          : (r.note ?? '没有需要写回的改动'),
      );
      onApplied?.();
    } catch (e) {
      setMessage(`写回失败:${errText(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const undo = async () => {
    if (!logId) return;
    setBusy(true);
    try {
      const r = await hunkUndo(logId);
      await load();
      setLogId(null);
      setMessage(r.already ? '该操作已经撤销过' : '已撤销上一次写回');
      onApplied?.();
    } catch (e) {
      setMessage(`撤销失败:${errText(e)}`);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="hunk-review">
      <div className="hunk-head">
        <span className="hunk-path" title={path}>
          {path}
        </span>
        <span className="hunk-stat">
          +{data?.additions ?? 0} −{data?.deletions ?? 0}
        </span>
      </div>

      {message && <div className="review-note">{message}</div>}

      {data?.truncated && <div className="hunk-note">{data.note ?? '文件过大,无法逐 hunk 审阅'}</div>}

      {data && !data.truncated && data.hunks.length === 0 && (
        <div className="hunk-note">{data.note ?? '与检查点没有差异'}</div>
      )}

      {data?.hunks.map((hunk) => (
        <div className="hunk" key={hunk.id}>
          <div className="hunk-title">
            <label className="hunk-reject">
              <input
                type="checkbox"
                aria-label={`拒绝 ${hunk.id}`}
                checked={allRejected(hunk, rejected)}
                onChange={() => toggle(hunk)}
              />
              拒绝
            </label>
            <span className="hunk-range">
              @@ -{hunk.old_start},{hunk.old_lines} +{hunk.new_start},{hunk.new_lines} @@
            </span>
          </div>
          {hunk.lines.map((line, i) => (
            <div key={`${hunk.id}:${i}`} className={`hunk-line ${KIND_CLASS[line.kind] ?? 'ctx'}`}>
              <span className="hunk-sign">{line.kind}</span>
              <span className="hunk-text">{line.text}</span>
            </div>
          ))}
        </div>
      ))}

      {data && !data.truncated && data.hunks.length > 0 && (
        <div className="hunk-actions">
          <button type="button" className="review-btn" onClick={() => void apply()} disabled={busy}>
            应用(拒绝 {rejected.length})
          </button>
          {logId && (
            <button type="button" className="review-btn" onClick={() => void undo()} disabled={busy}>
              撤销上次写回
            </button>
          )}
        </div>
      )}
    </div>
  );
}
