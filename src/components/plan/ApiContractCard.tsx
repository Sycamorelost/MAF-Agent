//! C3 接口契约卡(计划页)—— 前后端字段签名双向 diff。
//!
//! 用户给定两个文件路径,读原文解析结构体后比较:
//! 字段缺失、类型不一致、可选性不一致都会列出来,并标明方向。

import { useState } from 'react';
import { fsReadText } from '../../lib/ipc/fs';
import {
  diffContracts,
  parseRustStructs,
  parseTsStructs,
  type ContractDiff,
} from '../../lib/devworkbench/apiContract';

const KIND_LABEL: Record<ContractDiff['kind'], string> = {
  'missing-in-backend': '后端缺字段',
  'missing-in-frontend': '前端缺字段',
  'type-mismatch': '类型不一致',
  'optional-mismatch': '可选性不一致',
};

export function ApiContractCard({ sessionId }: { sessionId: string }) {
  const [tsPath, setTsPath] = useState('');
  const [rsPath, setRsPath] = useState('');
  const [diffs, setDiffs] = useState<ContractDiff[] | null>(null);
  const [stats, setStats] = useState<{ front: number; back: number } | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const compare = async () => {
    if (!tsPath.trim() || !rsPath.trim()) {
      setErr('需要同时填写前端 TS 与后端 Rust 文件路径');
      return;
    }
    setBusy(true);
    setErr(null);
    setDiffs(null);
    try {
      const [ts, rs] = await Promise.all([
        fsReadText(tsPath.trim(), undefined, undefined, sessionId),
        fsReadText(rsPath.trim(), undefined, undefined, sessionId),
      ]);
      const front = parseTsStructs(ts, tsPath.trim());
      const back = parseRustStructs(rs, rsPath.trim());
      setStats({ front: front.length, back: back.length });
      setDiffs(diffContracts(front, back));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dwb-card">
      <div className="dwb-card-head">
        <span className="dwb-card-title">接口契约</span>
        {diffs ? (
          <span className={`dwb-chip ${diffs.length > 0 ? 'warn' : 'ok'}`}>
            {diffs.length > 0 ? `${diffs.length} 处不一致` : '字段一致'}
          </span>
        ) : null}
        <span className="sp" />
        <button type="button" className="btn xs" disabled={busy} onClick={() => void compare()}>
          {busy ? '对比中…' : '对比'}
        </button>
      </div>

      <div className="scn-inline">
        <input
          value={tsPath}
          onChange={(e) => setTsPath(e.target.value)}
          placeholder="前端 TS 文件,如 src/lib/ipc/task.ts"
          aria-label="前端 TS 文件路径"
        />
        <input
          value={rsPath}
          onChange={(e) => setRsPath(e.target.value)}
          placeholder="后端 Rust 文件,如 src-tauri/src/tasks/mod.rs"
          aria-label="后端 Rust 文件路径"
        />
      </div>

      {err ? (
        <div className="dwb-err" role="alert">
          {err}
        </div>
      ) : null}
      {!diffs ? (
        <div className="dwb-muted">
          只比较两侧同名结构体;字段名按 camelCase / snake_case 归一,Option 视为可选。
        </div>
      ) : diffs.length === 0 ? (
        <div className="dwb-ok">
          已检查 {stats?.front ?? 0} 个前端结构体 / {stats?.back ?? 0} 个后端结构体:同名结构体字段一致。
        </div>
      ) : (
        <ul className="scn-issue-list">
          {diffs.slice(0, 30).map((d, i) => (
            <li key={`${d.struct}-${d.field}-${i}`} className="warn">
              <span className="scn-issue-kind">{KIND_LABEL[d.kind]}</span>
              <code className="plan-file">{d.struct}.{d.field}</code>
              <span>{d.detail}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
