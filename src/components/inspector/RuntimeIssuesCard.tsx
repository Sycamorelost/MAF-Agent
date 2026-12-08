//! 运行时错误卡(「运行」页)—— 把主窗口的 error / unhandledrejection 摊开给用户看。
//!
//! 只展示消息与来源;不展示请求体、令牌或完整堆栈。

import { useSyncExternalStore } from 'react';
import { clearRuntimeIssues, getRuntimeIssues, subscribeRuntimeIssues } from '../../lib/runtimeIssues';

function fmtTime(at: number): string {
  const d = new Date(at);
  const p = (n: number) => String(n).padStart(2, '0');
  return `${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
}

export function RuntimeIssuesCard() {
  const issues = useSyncExternalStore(subscribeRuntimeIssues, getRuntimeIssues, getRuntimeIssues);

  return (
    <div className="dwb-card">
      <div className="dwb-card-head">
        <span className="dwb-card-title">运行时错误</span>
        <span className="dwb-chip">{issues.length}</span>
        <span className="sp" />
        <button
          type="button"
          className="btn xs"
          disabled={issues.length === 0}
          onClick={() => clearRuntimeIssues()}
        >
          清空
        </button>
      </div>

      {issues.length === 0 ? (
        <div className="dwb-muted">本次运行没有捕获到脚本错误。</div>
      ) : (
        <ul className="dwb-issues">
          {issues.slice(-5).map((i, idx) => (
            <li key={`${i.at}-${idx}`} className="dwb-issue">
              <span className="dwb-issue-time">{fmtTime(i.at)}</span>
              <span className="dwb-issue-kind">
                {i.kind === 'unhandledrejection' ? '未处理的 Promise' : '脚本错误'}
              </span>
              <p className="dwb-issue-msg" title={i.source ?? undefined}>
                {i.message}
              </p>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
