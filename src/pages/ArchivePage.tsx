/**
 * 归档中心(/archive,V41/V42 重设计)。
 * 会话与项目都只隐藏不删除,属性完整保留,可随时恢复。
 * 搜索、类型切换与批量恢复都在一次聚合读取的数据上完成,不逐条查询。
 */

import { useCallback, useEffect, useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { uiConfirm } from '../components/confirmService';
import { listArchivedProjects, listProjects, setProjectArchived, type ProjectRow } from '../lib/ipc';
import { sessionOpenPath } from '../lib/workspace/openSession';
import { useSessionsStore } from '../stores/sessions';
import { ArchiveProjectList } from './archive/ArchiveProjectList';
import { ArchiveSessionList } from './archive/ArchiveSessionList';
import {
  filterProjects,
  filterSessions,
  pruneSelection,
  selectAllVisible,
  toggleSelection,
  type ArchiveKind,
} from './archive/archiveModel';
import '../styles/archive.css';

type ProjectState = 'loading' | 'ready' | 'error';
type Flash = { text: string; tone: 'ok' | 'err' } | null;

function errorHint(action: string): string {
  return `${action}失败,请检查连接后重试`;
}

export default function ArchivePage() {
  const nav = useNavigate();
  const archived = useSessionsStore((s) => s.archived);
  const loaded = useSessionsStore((s) => s.loaded);
  const loading = useSessionsStore((s) => s.loading);
  const refresh = useSessionsStore((s) => s.refresh);
  const unarchive = useSessionsStore((s) => s.unarchive);
  const removeMany = useSessionsStore((s) => s.removeMany);

  const [projects, setProjects] = useState<ProjectRow[]>([]);
  const [projectNames, setProjectNames] = useState<Record<string, string>>({});
  const [projectState, setProjectState] = useState<ProjectState>('loading');
  const [kind, setKind] = useState<ArchiveKind>('sessions');
  const [query, setQuery] = useState('');
  const [batch, setBatch] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [flash, setFlash] = useState<Flash>(null);

  const showFlash = (text: string, tone: 'ok' | 'err' = 'ok') => setFlash({ text, tone });

  const loadProjects = useCallback(() => {
    setProjectState('loading');
    void Promise.allSettled([listArchivedProjects(), listProjects()]).then(([archivedResult, allResult]) => {
      // 项目名映射用于会话行展示归属;部分失败不影响会话列表可用。
      const names: Record<string, string> = {};
      if (allResult.status === 'fulfilled') {
        allResult.value.forEach((p) => {
          names[p.id] = p.name;
        });
      }
      if (archivedResult.status === 'fulfilled') {
        archivedResult.value.forEach((p) => {
          names[p.id] = p.name;
        });
        setProjects(archivedResult.value);
        setProjectState('ready');
      } else {
        setProjectState('error');
      }
      setProjectNames(names);
    });
  }, []);

  useEffect(loadProjects, [loadProjects]);

  const visibleSessions = useMemo(
    () => filterSessions(archived, query, projectNames),
    [archived, query, projectNames],
  );
  const visibleProjects = useMemo(() => filterProjects(projects, query), [projects, query]);

  const changeQuery = (value: string) => {
    setQuery(value);
    // 搜索收窄后立即剔除不可见选择,避免批量恢复误伤被隐藏的记录。
    setSelected((prev) =>
      pruneSelection(
        prev,
        filterSessions(archived, value, projectNames).map((s) => s.id),
      ),
    );
  };

  const exitBatch = () => {
    setBatch(false);
    setSelected(new Set());
  };

  const restoreSessions = async (ids: string[]) => {
    if (ids.length === 0) return;
    setBusy(true);
    try {
      await unarchive(ids);
      showFlash(`已恢复 ${ids.length} 个会话`);
      setSelected(new Set());
    } catch {
      showFlash(errorHint('恢复会话'), 'err');
    } finally {
      setBusy(false);
    }
  };

  const restoreProject = async (project: ProjectRow) => {
    setBusy(true);
    try {
      await setProjectArchived(project.id, false);
      await refresh();
      loadProjects();
      showFlash(`已恢复项目「${project.name}」及其会话`);
    } catch {
      showFlash(errorHint('恢复项目'), 'err');
    } finally {
      setBusy(false);
    }
  };

  const removeSession = async (id: string, title: string) => {
    const ok = await uiConfirm({
      title: '删除会话',
      message: `将永久删除「${title || '未命名会话'}」及其消息、记忆与附件。\n此操作不可撤销。`,
      confirmText: '删除',
    });
    if (!ok) return;
    setBusy(true);
    try {
      await removeMany([id]);
      setSelected((prev) => {
        const next = new Set(prev);
        next.delete(id);
        return next;
      });
      showFlash('已删除 1 个会话');
    } catch {
      showFlash(errorHint('删除会话'), 'err');
    } finally {
      setBusy(false);
    }
  };

  const removeSelected = async () => {
    const ids = [...selected];
    if (ids.length === 0) return;
    const ok = await uiConfirm({
      title: '删除会话',
      message: `将永久删除选中的 ${ids.length} 个会话及其消息、记忆与附件。\n此操作不可撤销。`,
      confirmText: '删除',
    });
    if (!ok) return;
    setBusy(true);
    try {
      await removeMany(ids);
      showFlash(`已删除 ${ids.length} 个会话`);
      exitBatch();
    } catch {
      showFlash(errorHint('删除会话'), 'err');
    } finally {
      setBusy(false);
    }
  };

  const allVisibleSelected = visibleSessions.length > 0 && visibleSessions.every((s) => selected.has(s.id));

  return (
    <div className="arc-page">
      <header className="arc-head">
        <div className="arc-head-main">
          <h1 className="arc-page-title">归档</h1>
          <span className="arc-total">共 {archived.length + projects.length} 项</span>
        </div>
        <p className="arc-desc">归档只隐藏、不删除,所有内容原样保留,随时可以恢复。</p>
        <div className="arc-head-actions">
          <button
            type="button"
            className="arc-btn primary"
            disabled={busy || archived.length === 0}
            onClick={() => void restoreSessions(archived.map((s) => s.id))}
          >
            全部恢复会话
          </button>
        </div>
      </header>

      <div className="arc-toolbar">
        <div className="arc-tabs" role="group" aria-label="归档类型">
          <button
            type="button"
            className={`arc-tab${kind === 'sessions' ? ' is-active' : ''}`}
            aria-pressed={kind === 'sessions'}
            onClick={() => setKind('sessions')}
          >
            会话 <span className="arc-tab-count">{archived.length}</span>
          </button>
          <button
            type="button"
            className={`arc-tab${kind === 'projects' ? ' is-active' : ''}`}
            aria-pressed={kind === 'projects'}
            onClick={() => setKind('projects')}
          >
            项目 <span className="arc-tab-count">{projects.length}</span>
          </button>
        </div>
        <div className="arc-search">
          <input
            type="search"
            value={query}
            aria-label="搜索归档"
            placeholder="搜索标题、项目或路径"
            onChange={(e) => changeQuery(e.target.value)}
          />
        </div>
        {kind === 'sessions' && archived.length > 0 && (
          <button
            type="button"
            className={`arc-btn${batch ? ' active' : ''}`}
            aria-pressed={batch}
            onClick={() => (batch ? exitBatch() : setBatch(true))}
          >
            {batch ? '退出批量' : '批量管理'}
          </button>
        )}
      </div>

      {batch && kind === 'sessions' && (
        <div className="arc-batch-bar">
          <span className="arc-batch-count">已选 {selected.size} 项</span>
          <button
            type="button"
            className="arc-btn"
            onClick={() =>
              setSelected(allVisibleSelected ? new Set() : selectAllVisible(visibleSessions.map((s) => s.id)))
            }
          >
            {allVisibleSelected ? '取消全选' : '全选当前结果'}
          </button>
          <button
            type="button"
            className="arc-btn primary"
            disabled={busy || selected.size === 0}
            onClick={() => void restoreSessions([...selected])}
          >
            恢复所选
          </button>
          <button
            type="button"
            className="arc-btn danger"
            disabled={busy || selected.size === 0}
            onClick={() => void removeSelected()}
          >
            删除所选
          </button>
        </div>
      )}

      <div className="arc-body">
        {kind === 'sessions' ? (
          <>
            {(!loaded || loading) && <div className="arc-notice">正在整理归档会话…</div>}
            {loaded && archived.length === 0 && (
              <div className="arc-notice">还没有归档的会话。在侧栏右键任意会话,选择「归档会话」即可。</div>
            )}
            {loaded && archived.length > 0 && visibleSessions.length === 0 && (
              <div className="arc-notice">
                没有匹配「{query.trim()}」的会话。
                <button type="button" className="arc-link" onClick={() => changeQuery('')}>
                  清除搜索
                </button>
              </div>
            )}
            {visibleSessions.length > 0 && (
              <ArchiveSessionList
                items={visibleSessions}
                projectNames={projectNames}
                batch={batch}
                selected={selected}
                onToggle={(id) => setSelected((prev) => toggleSelection(prev, id))}
                onOpen={(id) => nav(sessionOpenPath(id))}
                onRestore={(id) => void restoreSessions([id])}
                onDelete={(id, title) => void removeSession(id, title)}
              />
            )}
          </>
        ) : (
          <>
            {projectState === 'loading' && <div className="arc-notice">正在整理归档项目…</div>}
            {projectState === 'error' && (
              <div className="arc-notice is-error">
                归档项目暂时读取失败,会话归档仍可正常使用。
                <button type="button" className="arc-link" onClick={loadProjects}>
                  重试
                </button>
              </div>
            )}
            {projectState === 'ready' && projects.length === 0 && (
              <div className="arc-notice">还没有归档的项目。在侧栏右键项目名称,选择「归档项目」即可。</div>
            )}
            {projectState === 'ready' && projects.length > 0 && visibleProjects.length === 0 && (
              <div className="arc-notice">
                没有匹配「{query.trim()}」的项目。
                <button type="button" className="arc-link" onClick={() => changeQuery('')}>
                  清除搜索
                </button>
              </div>
            )}
            {visibleProjects.length > 0 && (
              <ArchiveProjectList items={visibleProjects} onRestore={(p) => void restoreProject(p)} />
            )}
          </>
        )}
      </div>

      {flash && (
        <div className={`arc-toast${flash.tone === 'err' ? ' is-error' : ''}`} role="status">
          {flash.text}
          <button
            type="button"
            className="arc-toast-close"
            aria-label="关闭提示"
            onClick={() => setFlash(null)}
          >
            ×
          </button>
        </div>
      )}
    </div>
  );
}
