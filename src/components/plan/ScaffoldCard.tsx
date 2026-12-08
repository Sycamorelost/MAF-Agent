//! C6 脚手架卡(计划页)—— 选模板 → 预览文件 → 写入工作区 → 首次验证命令。

import { useMemo, useState } from 'react';
import { fsWriteText } from '../../lib/ipc/fs';
import { scaffoldProject, type ScaffoldKind } from '../../lib/devworkbench/scaffold';

const KINDS: Array<{ id: ScaffoldKind; label: string }> = [
  { id: 'frontend', label: '前端应用' },
  { id: 'fullstack', label: '全栈应用' },
  { id: 'script', label: '脚本项目' },
];

export function ScaffoldCard({ sessionId }: { sessionId: string }) {
  const [kind, setKind] = useState<ScaffoldKind>('frontend');
  const [name, setName] = useState('my-app');
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);

  const plan = useMemo(() => scaffoldProject(kind, name), [kind, name]);

  const write = async () => {
    setBusy(true);
    setMsg(null);
    let done = 0;
    try {
      for (const file of plan.files) {
        await fsWriteText(file.path, file.content, sessionId);
        done += 1;
      }
      setMsg({ ok: true, text: `已写入 ${done} 个文件;下一步按下方命令做首次验证` });
    } catch (e) {
      setMsg({
        ok: false,
        text: `写入 ${done}/${plan.files.length} 个文件后失败:${e instanceof Error ? e.message : String(e)}`,
      });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dwb-card">
      <div className="dwb-card-head">
        <span className="dwb-card-title">项目脚手架</span>
        <span className="dwb-chip">{plan.files.length} 个文件</span>
        <span className="sp" />
        <button type="button" className="btn xs primary" disabled={busy} onClick={() => void write()}>
          {busy ? '写入中…' : '写入工作区'}
        </button>
      </div>

      <div className="scn-inline">
        <select value={kind} onChange={(e) => setKind(e.target.value as ScaffoldKind)} aria-label="脚手架类型">
          {KINDS.map((k) => (
            <option key={k.id} value={k.id}>
              {k.label}
            </option>
          ))}
        </select>
        <input value={name} onChange={(e) => setName(e.target.value)} placeholder="目录名前缀" aria-label="项目名" />
      </div>

      <div className="dwb-muted">
        {plan.notes.join(' ')} 写入会自动备份同名文件,不会删除已有内容以外的文件。
      </div>
      <div className="scn-file-list">
        {plan.files.map((f) => (
          <code key={f.path} className="plan-file" title={`${f.content.length} 字符`}>
            {f.path}
          </code>
        ))}
      </div>
      <div className="scn-sub-title">首次验证</div>
      <ol className="scn-verify-list">
        {plan.verify.map((cmd) => (
          <li key={cmd}>
            <code className="plan-file">{cmd}</code>
          </li>
        ))}
      </ol>
      {msg ? (
        <div className={msg.ok ? 'dwb-ok' : 'dwb-err'} role={msg.ok ? undefined : 'alert'}>
          {msg.text}
        </div>
      ) : null}
    </div>
  );
}
