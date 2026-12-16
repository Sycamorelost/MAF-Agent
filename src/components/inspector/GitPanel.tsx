//! D-03:本地 Git 面板(检查器「Git」页签)。
//!
//! 读写都走本地 git CLI;不提供 push / PR / CI / 自动合并。
//! 未安装 Git 或非仓库时只显示降级说明,不报错、不阻塞其余页签。

import { useCallback, useEffect, useState } from 'react';
import { IconHistory, IconRefresh } from '../icons';
import { readComposerDraft, writeComposerDraft } from '../../stores/composerDrafts';
import {
  gitBlame,
  gitBranchCreate,
  gitCheckout,
  gitCommit,
  gitCommitMessageSuggest,
  gitConflicts,
  gitDiff,
  gitLog,
  gitStage,
  gitStashList,
  gitStashRestore,
  gitStatus,
  gitUnstage,
  type GitBlameLine,
  type GitCommitEntry,
  type GitConflictBlock,
  type GitFileDiff,
  type GitFileEntry,
  type GitRepoStatus,
  type GitStashEntry,
} from '../../lib/ipc/git';
import { GitDetail } from './GitDetail';
import { GitFileGroup } from './GitFileGroup';
import '../../styles/git.css';

const errText = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** 当前展开的文件详情;staged 决定看哪一侧差异。 */
interface OpenTarget {
  path: string;
  staged: boolean;
  conflict: boolean;
}

function togglePath(list: string[], path: string): string[] {
  return list.includes(path) ? list.filter((p) => p !== path) : [...list, path];
}

export function GitPanel({ sessionId, visible = true }: { sessionId: string; visible?: boolean }) {
  const [status, setStatus] = useState<GitRepoStatus | null>(null);
  const [stashes, setStashes] = useState<GitStashEntry[]>([]);
  const [commits, setCommits] = useState<GitCommitEntry[]>([]);
  const [showLog, setShowLog] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [stagedSel, setStagedSel] = useState<string[]>([]);
  const [dirtySel, setDirtySel] = useState<string[]>([]);
  const [open, setOpen] = useState<OpenTarget | null>(null);
  const [diff, setDiff] = useState<GitFileDiff | null>(null);
  const [blame, setBlame] = useState<GitBlameLine[] | null>(null);
  const [conflicts, setConflicts] = useState<GitConflictBlock[]>([]);
  const [message, setMessage] = useState('');
  const [branch, setBranch] = useState('');

  const load = useCallback(async () => {
    try {
      const st = await gitStatus(sessionId);
      setStatus(st);
      setError(null);
      setStashes(st.is_repo ? await gitStashList(sessionId).catch(() => []) : []);
    } catch (e) {
      setError(`Git 状态读取失败:${errText(e)}`);
    }
  }, [sessionId]);

  useEffect(() => {
    if (!visible) return;
    void load();
  }, [load, visible]);

  const openFile = async (file: GitFileEntry, staged: boolean, conflict: boolean) => {
    setOpen({ path: file.path, staged, conflict });
    setDiff(null);
    setBlame(null);
    setConflicts([]);
    try {
      setDiff(await gitDiff(sessionId, file.path, staged));
      if (conflict) setConflicts(await gitConflicts(sessionId, file.path));
    } catch (e) {
      setError(`差异读取失败:${errText(e)}`);
    }
  };

  const run = async (label: string, fn: () => Promise<void>) => {
    setBusy(true);
    try {
      await fn();
    } catch (e) {
      setError(`${label}失败:${errText(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const stage = (paths: string[]) =>
    run('暂存', async () => {
      if (paths.length === 0) return;
      await gitStage(sessionId, paths);
      setDirtySel([]);
      await load();
    });

  const unstage = (paths: string[]) =>
    run('取消暂存', async () => {
      if (paths.length === 0) return;
      await gitUnstage(sessionId, paths);
      setStagedSel([]);
      await load();
    });

  const commit = () =>
    run('提交', async () => {
      if (!message.trim()) return;
      const c = await gitCommit(sessionId, message);
      setMessage('');
      setStagedSel([]);
      setNotice(`已提交 ${c.short}:${c.subject}`);
      await load();
    });

  const suggest = () =>
    run('生成提交信息', async () => {
      setMessage(await gitCommitMessageSuggest(sessionId));
    });

  const createBranch = () =>
    run('新建分支', async () => {
      const name = branch.trim();
      if (!name) return;
      await gitBranchCreate(sessionId, name, true);
      setBranch('');
      setNotice(`已新建并切换到 ${name}`);
      await load();
    });

  const switchBranch = () =>
    run('切换分支', async () => {
      const name = branch.trim();
      if (!name) return;
      await gitCheckout(sessionId, name);
      setBranch('');
      await load();
    });

  const restoreStash = (index: number) =>
    run('恢复 stash', async () => {
      await gitStashRestore(sessionId, index, false);
      setNotice(`已恢复 stash@{${index}}(记录保留)`);
      await load();
    });

  const loadBlame = () =>
    run('读取 blame', async () => {
      if (!open) return;
      setBlame(await gitBlame(sessionId, open.path, 200));
    });

  const toggleLog = async (next: boolean) => {
    setShowLog(next);
    if (!next) return;
    await run('读取历史', async () => {
      setCommits(await gitLog(sessionId, 20));
    });
  };

  // 冲突块写进输入框草稿,由用户决定是否发送;不自动调用模型。
  const explainConflict = () => {
    if (!open || conflicts.length === 0) return;
    const blocks = conflicts
      .map(
        (c, i) =>
          `### 冲突 ${i + 1}(第 ${c.start_line}-${c.end_line} 行)\n` +
          `当前分支:\n\`\`\`\n${c.ours}\n\`\`\`\n` +
          `合入分支:\n\`\`\`\n${c.theirs}\n\`\`\``,
      )
      .join('\n\n');
    const text = `请解释并给出合并冲突文件 \`${open.path}\` 的建议解决方案:\n\n${blocks}`;
    const draft = readComposerDraft(sessionId);
    writeComposerDraft(sessionId, {
      text: draft.text ? `${draft.text}\n\n${text}` : text,
      attachments: draft.attachments,
    });
    window.dispatchEvent(new CustomEvent('composer-draft-updated', { detail: { sessionId } }));
    setNotice('冲突已写入输入框草稿');
  };

  const repo = status?.is_repo ?? false;
  const stagedCount = status?.staged.length ?? 0;

  return (
    <section className="git-panel">
      <header className="git-head">
        <span className="git-branch" title={status?.root}>
          {status?.detached ? '分离头指针' : status?.branch || '—'}
        </span>
        {repo && (
          <span className="git-sync">
            ↑{status?.ahead ?? 0} ↓{status?.behind ?? 0}
          </span>
        )}
        <span className="git-head-actions">
          <button
            type="button"
            className="git-btn"
            onClick={() => void load()}
            disabled={busy}
            title="刷新 Git 状态"
          >
            <IconRefresh size={12} />
          </button>
        </span>
      </header>

      {error && <div className="git-error">{error}</div>}
      {notice && <div className="git-note">{notice}</div>}

      {status && !repo && <div className="git-empty">{status.message ?? '当前工作区不是 Git 仓库'}</div>}

      {repo && status && (
        <>
          <GitFileGroup
            title="冲突"
            files={status.conflicted}
            side="index"
            selected={[]}
            onToggle={() => {}}
            onOpen={(f) => void openFile(f, false, true)}
            activePath={open?.path ?? null}
          />
          <GitFileGroup
            title="已暂存"
            files={status.staged}
            side="index"
            selected={stagedSel}
            onToggle={(p) => setStagedSel((s) => togglePath(s, p))}
            onOpen={(f) => void openFile(f, true, false)}
            action={{
              label: '取消暂存',
              onClick: () => void unstage(stagedSel),
              disabled: busy || stagedSel.length === 0,
            }}
            activePath={open?.path ?? null}
          />
          <GitFileGroup
            title="未暂存"
            files={status.unstaged}
            side="worktree"
            selected={dirtySel}
            onToggle={(p) => setDirtySel((s) => togglePath(s, p))}
            onOpen={(f) => void openFile(f, false, false)}
            action={{
              label: '暂存',
              onClick: () => void stage(dirtySel),
              disabled: busy || dirtySel.length === 0,
            }}
            activePath={open?.path ?? null}
          />
          <GitFileGroup
            title="未跟踪"
            files={status.untracked}
            side="index"
            selected={dirtySel}
            onToggle={(p) => setDirtySel((s) => togglePath(s, p))}
            onOpen={(f) => void openFile(f, false, false)}
            action={{
              label: '暂存',
              onClick: () => void stage(dirtySel),
              disabled: busy || dirtySel.length === 0,
            }}
            activePath={open?.path ?? null}
          />

          {stagedCount === 0 && status.unstaged.length === 0 && status.untracked.length === 0 && (
            <div className="git-empty">工作区干净,没有待提交的改动。</div>
          )}

          <div className="git-commit">
            <textarea
              className="git-commit-input"
              value={message}
              onChange={(e) => setMessage(e.target.value)}
              placeholder="提交信息(仅本地仓库)"
              rows={2}
            />
            <div className="git-commit-row">
              <button type="button" className="git-btn" onClick={() => void suggest()} disabled={busy}>
                生成信息
              </button>
              <button
                type="button"
                className="git-btn primary"
                onClick={() => void commit()}
                disabled={busy || stagedCount === 0 || !message.trim()}
              >
                提交 {stagedCount > 0 ? `(${stagedCount})` : ''}
              </button>
            </div>
          </div>

          <div className="git-branch-row">
            <input
              className="git-input"
              value={branch}
              onChange={(e) => setBranch(e.target.value)}
              placeholder="分支名,如 feature/x"
              aria-label="分支名"
            />
            <button
              type="button"
              className="git-btn"
              onClick={() => void createBranch()}
              disabled={busy || !branch.trim()}
            >
              新建并切换
            </button>
            <button
              type="button"
              className="git-btn"
              onClick={() => void switchBranch()}
              disabled={busy || !branch.trim()}
            >
              切换
            </button>
          </div>

          {stashes.length > 0 && (
            <div className="git-group">
              <div className="git-group-head">
                <span className="git-group-title">Stash {stashes.length}</span>
              </div>
              <ul className="git-files">
                {stashes.map((s) => (
                  <li key={s.name} className="git-file">
                    <span className="git-file-name" title={s.subject}>
                      {s.name} {s.subject}
                    </span>
                    <button
                      type="button"
                      className="git-btn"
                      onClick={() => void restoreStash(s.index)}
                      disabled={busy}
                    >
                      恢复
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          )}

          <div className="git-group">
            <div className="git-group-head">
              <button type="button" className="git-btn" onClick={() => void toggleLog(!showLog)}>
                <IconHistory size={12} /> 历史
              </button>
            </div>
            {showLog && (
              <ul className="git-files">
                {commits.length === 0 && <li className="git-empty">暂无提交记录。</li>}
                {commits.map((c) => (
                  <li key={c.hash} className="git-commit-item" title={`${c.author} ${c.date}`}>
                    <span className="git-code">{c.short}</span>
                    <span className="git-file-name">{c.subject}</span>
                  </li>
                ))}
              </ul>
            )}
          </div>
        </>
      )}

      {open && diff && (
        <GitDetail
          path={open.path}
          diff={diff}
          conflicts={conflicts}
          blame={blame}
          onBlame={() => void loadBlame()}
          onClose={() => setOpen(null)}
          onExplain={explainConflict}
        />
      )}
    </section>
  );
}
