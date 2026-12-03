//! M4 变更视图(§8.2)—— 变更集 + 快照 + Diff + 单文件恢复,合并到「计划」页签。
//!
//! 为什么合并:变更集是计划的产物;"变更"曾是独立页签但没有任何入口(不可达),
//! 独立成页既多开一栏,也和计划页的归因/回滚重复。这里只保留一条链路:
//! 变更集(基线散列) → 备份(每步快照) → Diff → 恢复。
//!
//! 诚实口径:散列≠基线只说明「和批准时不同」,不冒充"冲突";只有跑完收尾后
//! 又被改动,才标为「基线后再次改动」。

import { useMemo, useState } from 'react';
import { fsBackupRead, fsReadText, fsRestore, type FsBackup } from '../../lib/ipc';
import { diffLines } from '../../lib/diffLines';
import { fmtBytes } from '../../lib/toolTrace';
import { normalizePath } from '../../lib/devworkbench/types';
import { hashFileContent, workbenchVfs } from '../../lib/devworkbench/workbenchVfs';
import { useDevPlanStore } from '../../stores/devPlan';
import { IconCompare, IconInfo, IconRestore } from '../icons';
import type { WorkbenchData } from '../inspector/useWorkbenchData';
import { uiConfirm } from '../confirmService';

export type DriftState = 'same' | 'changed' | 'drift' | 'unknown';

const DRIFT_TEXT: Record<DriftState, string> = {
  same: '未改动',
  changed: '与基线不同',
  drift: '基线后再次改动',
  unknown: '未校验',
};

interface DiffState {
  rel: string;
  rows: ReturnType<typeof diffLines>;
}

function fmtTime(created: string): string {
  const m = /(\d{2}):(\d{2})/.exec(created);
  return m ? `${m[1]}:${m[2]}` : created;
}

export function ChangesCard({ data }: { data: WorkbenchData | null }) {
  const changeSet = useDevPlanStore((s) => s.changeSet);
  const deltas = useDevPlanStore((s) => s.deltas);
  const [diff, setDiff] = useState<DiffState | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [drift, setDrift] = useState<Record<string, DriftState>>({});

  const backups = data?.backups ?? [];
  const sessionId = data?.sessionId ?? null;

  /** 按 rel 分组(后端 list 已按 created desc) */
  const groups = useMemo(() => {
    const map = new Map<string, FsBackup[]>();
    for (const b of backups) {
      const arr = map.get(b.rel) ?? [];
      arr.push(b);
      map.set(b.rel, arr);
    }
    return [...map.entries()];
  }, [backups]);

  const focus = groups[0]?.[1][0] ?? null;

  const showDiff = async (b: FsBackup) => {
    setError(null);
    try {
      const [oldText, newText] = await Promise.all([
        fsBackupRead(b.id),
        fsReadText(b.rel, undefined, undefined, sessionId).catch(() => '(当前文件不存在或不可读)'),
      ]);
      setDiff({ rel: b.rel, rows: diffLines(oldText, newText) });
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const restore = async (b: FsBackup) => {
    if (
      !(await uiConfirm({
        title: '恢复此文件',
        message: `文件:${b.rel}\n备份时间:${b.created}\n\n恢复前会自动再备份一次当前内容;其他文件不受影响。`,
      }))
    ) {
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await fsRestore(b.id, sessionId);
      await data?.refreshBackups();
      setDiff(null);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  /** 重新读取变更集文件,和基线/归因散列比对 */
  const checkDrift = async () => {
    if (!changeSet) return;
    setBusy(true);
    setError(null);
    try {
      const vfs = workbenchVfs(sessionId);
      const afterMap = new Map(deltas.map((d) => [normalizePath(d.path), d.after]));
      const next: Record<string, DriftState> = {};
      for (const f of changeSet.files) {
        const content = await vfs.get(f.path);
        if (content == null) {
          next[f.path] = f.hash ? 'changed' : 'same';
          continue;
        }
        const cur = await hashFileContent(content);
        if (cur === f.hash) {
          next[f.path] = 'same';
          continue;
        }
        const after = afterMap.get(normalizePath(f.path));
        next[f.path] = after && after !== cur ? 'drift' : 'changed';
      }
      setDrift(next);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  if (!changeSet && groups.length === 0) {
    return (
      <div className="dwb-card">
        <div className="dwb-card-head">
          <span className="dwb-card-title">变更</span>
        </div>
        <div className="dwb-muted">
          还没有文件变更。批准计划后会自动记录基线;模型写入文件前会自动备份。
        </div>
      </div>
    );
  }

  return (
    <div className="dwb-card">
      <div className="dwb-card-head">
        <span className="dwb-card-title">变更</span>
        <span className="sp" />
        {changeSet ? (
          <button type="button" className="btn xs" disabled={busy} onClick={() => void checkDrift()}>
            校验基线
          </button>
        ) : null}
      </div>

      {error ? <div className="dwb-err">{error}</div> : null}

      {/* 变更集:批准计划时记下的基线文件 */}
      {changeSet ? (
        <>
          <div className="dwb-muted">
            变更集 {changeSet.id.slice(-6)} · {changeSet.files.length} 个文件 · 状态 {changeSet.status}
          </div>
          <ul className="dwb-cs-files">
            {changeSet.files.map((f) => {
              const st = drift[f.path] ?? 'unknown';
              const hasDrift = Object.keys(drift).length > 0;
              return (
                <li key={f.path} className="dwb-cs-file">
                  <span className="p" title={f.path}>{f.path}</span>
                  <span className={`s ${hasDrift ? (st === 'same' ? 'same' : st === 'drift' ? 'conflict' : 'changed') : 'same'}`}>
                    {hasDrift ? DRIFT_TEXT[st] : '未校验'}
                  </span>
                </li>
              );
            })}
          </ul>
        </>
      ) : null}

      {/* 备份快照 + 文件列表 */}
      {groups.length > 0 ? (
        <>
          <div className="dwb-muted">
            备份快照 {backups.length} 条 · {groups.length} 个文件
            {focus ? ` · 最近 ${fmtTime(focus.created)}` : ''}
          </div>
          {groups.map(([rel, list]) => (
            <div key={rel} className="insp-change-row">
              <button
                type="button"
                className="insp-change-name"
                title="对比备份与当前文件"
                onClick={() => void showDiff(list[0])}
              >
                {rel}
              </button>
              <span className="insp-change-meta">
                {list.length} 次 · {fmtBytes(list[0].bytes)}
              </span>
              <button
                type="button"
                className="btn-ghost btn-xs"
                title="对比备份与当前文件"
                onClick={() => void showDiff(list[0])}
              >
                <IconCompare size={12} />
                对比
              </button>
            </div>
          ))}
        </>
      ) : null}

      {diff ? (
        <div className="insp-diff">
          <div className="insp-diff-head">
            <span className="insp-diff-title">{diff.rel}</span>
            <span className="insp-diff-legend">
              <i className="del" /> 备份 <i className="add" /> 当前
            </span>
            <span className="sp" />
            <button type="button" className="btn-ghost btn-xs" onClick={() => setDiff(null)}>
              收起
            </button>
          </div>
          <div className="insp-diff-body">
            {diff.rows.map((r, i) => (
              <div
                key={i}
                className={`insp-diff-line${
                  r.left?.type === 'del' ? ' del' : r.right?.type === 'add' ? ' add' : ''
                }`}
              >
                {r.left?.text ?? r.right?.text ?? ''}
              </div>
            ))}
          </div>
        </div>
      ) : null}

      {/* 单文件恢复:原来的"仅恢复此文件 / 恢复到此步"两个按钮实际做同一件事,
          只保留一个,并在说明里写清范围 */}
      {focus ? (
        <div className="insp-rollback">
          <div className="insp-rollback-title">恢复此文件到最近备份</div>
          <div className="insp-rollback-desc">
            只影响 {focus.rel};恢复前会再备份当前内容,历史不丢。
          </div>
          <div className="insp-rollback-ops">
            <button type="button" className="btn-ghost btn-xs" disabled={busy} onClick={() => void restore(focus)}>
              <IconRestore size={12} />
              恢复 {focus.rel}
            </button>
          </div>
        </div>
      ) : null}

      <div className="insp-note">
        <IconInfo size={12} />
        回滚不删除历史,也不撤回已发送的消息;PDF 等二进制文件只支持整文件替换。
      </div>
    </div>
  );
}
