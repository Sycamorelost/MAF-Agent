//! Git 文件分组(D-03):一组文件 + 批量操作 + 单击查看差异。

import type { GitFileEntry } from '../../lib/ipc/git';

interface Props {
  title: string;
  files: GitFileEntry[];
  /** 状态码取自 index 还是 worktree */
  side: 'index' | 'worktree';
  selected: string[];
  onToggle: (path: string) => void;
  onOpen: (file: GitFileEntry) => void;
  /** 批量操作;冲突组不提供 */
  action?: { label: string; onClick: () => void; disabled: boolean };
  activePath: string | null;
}

function codeOf(file: GitFileEntry, side: 'index' | 'worktree'): string {
  const raw = side === 'index' ? file.index_status : file.worktree_status;
  return raw && raw !== '.' ? raw : '?';
}

export function GitFileGroup({ title, files, side, selected, onToggle, onOpen, action, activePath }: Props) {
  if (files.length === 0) return null;
  return (
    <div className="git-group">
      <div className="git-group-head">
        <span className="git-group-title">
          {title} {files.length}
        </span>
        {action && (
          <button type="button" className="git-btn" onClick={action.onClick} disabled={action.disabled}>
            {action.label}
          </button>
        )}
      </div>
      <ul className="git-files">
        {files.map((f) => (
          <li key={`${f.path}:${f.orig_path ?? ''}`} className="git-file">
            {action && (
              <input
                type="checkbox"
                className="git-check"
                aria-label={`选择 ${f.path}`}
                checked={selected.includes(f.path)}
                onChange={() => onToggle(f.path)}
              />
            )}
            <button
              type="button"
              className={`git-file-path${f.path === activePath ? ' active' : ''}`}
              onClick={() => onOpen(f)}
              title={f.path}
            >
              <span className={`git-code ${codeOf(f, side)}`}>{codeOf(f, side)}</span>
              <span className="git-file-name">{f.path}</span>
              {f.orig_path && <span className="git-orig">← {f.orig_path}</span>}
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
