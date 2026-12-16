//! Git 文件详情(D-03):差异 / blame / 冲突块。
//!
//! 冲突只做展示与「让 AI 解释」写草稿,不自动改文件、不自动提交。

import type { GitBlameLine, GitConflictBlock, GitFileDiff } from '../../lib/ipc/git';
import { GitDiffView } from './GitDiffView';

interface Props {
  path: string;
  diff: GitFileDiff;
  conflicts: GitConflictBlock[];
  blame: GitBlameLine[] | null;
  onBlame: () => void;
  onClose: () => void;
  onExplain: () => void;
}

export function GitDetail({ path, diff, conflicts, blame, onBlame, onClose, onExplain }: Props) {
  return (
    <div className="git-detail">
      <div className="git-detail-head">
        <span className="git-detail-path">{path}</span>
        <span className="git-detail-actions">
          <button type="button" className="git-btn" onClick={onBlame}>
            blame
          </button>
          <button type="button" className="git-btn" onClick={onClose}>
            关闭
          </button>
        </span>
      </div>
      <GitDiffView diff={diff} />
      {conflicts.length > 0 && (
        <div className="git-conflicts">
          <div className="git-group-head">
            <span className="git-group-title">冲突 {conflicts.length}</span>
            <button type="button" className="git-btn" onClick={onExplain}>
              让 AI 解释
            </button>
          </div>
          {conflicts.map((c) => (
            <div className="git-conflict" key={`${c.start_line}:${c.end_line}`}>
              <div className="git-conflict-head">
                第 {c.start_line}-{c.end_line} 行
              </div>
              <pre className="git-conflict-side ours">{c.ours}</pre>
              <pre className="git-conflict-side theirs">{c.theirs}</pre>
            </div>
          ))}
        </div>
      )}
      {blame && (
        <ul className="git-blame">
          {blame.map((b) => (
            <li key={`${b.line}:${b.short}`} className="git-blame-line">
              <span className="git-code">{b.short}</span>
              <span className="git-blame-author">{b.author}</span>
              <span className="git-line-text">{b.content}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
