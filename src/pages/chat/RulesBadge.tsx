import { useEffect, useState } from 'react';
import * as ipc from '../../lib/ipc';
import { IconFileText } from '../../components/icons';

/**
 * N5:会话头「规则」徽标。
 *
 * 展示本轮会注入哪些 AGENTS.md / CLAUDE.md(工作区根 → 当前操作目录),
 * 以及因 32K 预算未注入的条目;没有规则文件时不渲染。
 */
export function RulesBadge({ sessionId }: { sessionId: string }) {
  const [info, setInfo] = useState<ipc.RulesInfo | null>(null);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    let alive = true;
    ipc
      .rulesInspect(sessionId)
      .then((i) => {
        if (alive) setInfo(i.sources.length > 0 ? i : null);
      })
      .catch(() => {
        if (alive) setInfo(null);
      });
    return () => {
      alive = false;
    };
  }, [sessionId]);
  if (!info) return null;
  const total = info.sources.reduce((n, s) => n + s.chars, 0);
  const cut = info.sources.filter((s) => s.truncated).length;
  return (
    <span className="branch-chip-wrap">
      <button
        type="button"
        className={`mem-badge rules-badge${cut > 0 ? ' warn' : ''}`}
        title="项目约定:点击查看本轮注入了哪些 AGENTS.md / CLAUDE.md"
        onClick={() => setOpen((v) => !v)}
      >
        <IconFileText size={13} />
        <span>规则 {info.sources.length}</span>
        {cut > 0 && <em>{cut} 项未注入</em>}
      </button>
      {open && (
        <>
          <div className="cmd-backdrop" onClick={() => setOpen(false)} />
          <div className="branch-pop rules-pop">
            <div className="rules-pop-head">
              项目约定(根 → 当前目录){total} 字符 / 上限 {info.budget}
            </div>
            {info.sources.map((s) => (
              <div key={s.path} className="rules-pop-item">
                <span className="rules-pop-path">{s.path}</span>
                <span className="rules-pop-meta">
                  {s.chars} 字符{s.truncated ? ' · 超出预算未注入' : ''}
                </span>
              </div>
            ))}
          </div>
        </>
      )}
    </span>
  );
}
