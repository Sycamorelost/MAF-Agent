//! Git 差异渲染(D-03):hunk 头 + 逐行 +/- ;二进制与截断显式说明,不伪装成完整差异。

import type { GitFileDiff } from '../../lib/ipc/git';

const KIND_CLASS: Record<string, string> = { '+': 'add', '-': 'del' };

export function GitDiffView({ diff }: { diff: GitFileDiff }) {
  return (
    <div className="git-diff">
      <div className="git-diff-head">
        <span className="git-diff-path" title={diff.path}>
          {diff.old_path ? `${diff.old_path} → ${diff.path}` : diff.path}
        </span>
        <span className="git-diff-stat">
          <span className="git-add">+{diff.additions}</span>
          <span className="git-del">−{diff.deletions}</span>
        </span>
      </div>

      {diff.note && <div className="git-note">{diff.note}</div>}
      {diff.binary && <div className="git-note">二进制文件,不展示逐行差异</div>}

      {diff.hunks.map((h) => (
        <div className="git-hunk" key={h.index}>
          <div className="git-hunk-head">{h.header}</div>
          {h.lines.map((l, i) => (
            <div key={`${h.index}:${i}`} className={`git-line ${KIND_CLASS[l.kind] ?? ''}`}>
              <span className="git-line-sign">{l.kind === ' ' ? ' ' : l.kind}</span>
              <span className="git-line-text">{l.text}</span>
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}
