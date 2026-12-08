import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useNavigate, useSearchParams } from 'react-router-dom';
import * as ipc from '../lib/ipc';
import type { MemoryEntry, MemoryScope, ProjectRow } from '../lib/ipc';
import { useSessionsStore } from '../stores/sessions';
import { useMemoryStore } from '../stores/memory';
import { sessionOpenPath } from '../lib/workspace/openSession';
import { EntryList } from '../components/memory/EntryList';
import { EntryEditor } from '../components/memory/EntryEditor';
import { InjectPreview } from '../components/memory/InjectPreview';
import { GraphView } from '../components/memory/GraphView';
import { MemoryTabs, TAB_LABEL, type MemoryTab } from '../components/memory/MemoryTabs';
import { SharedContextCard } from '../components/memory/SharedContextCard';
import { ScopeNav } from '../components/memory/ScopeNav';
import { MemoryListHeader } from '../components/memory/MemoryListHeader';
import { useSimilarEntries } from './memory/useSimilarEntries';
import { uiConfirm } from '../components/confirmService';
import { IconBrain } from '../components/icons';

/**
 * 统一记忆中心(/memory):全局 / 项目 / 会话 / 知识图谱 四视图。
 * 条目是唯一事实源,memory.md 只是渲染副本;候选收件箱与注入预览同页完成。
 */
export default function MemoryPage() {
  const nav = useNavigate();
  const [params] = useSearchParams();
  const sessions = useSessionsStore((s) => s.sessions);
  const refreshSessions = useSessionsStore((s) => s.refresh);
  const memoryBody = useMemoryStore((s) => {
    const sid = params.get('session');
    return sid ? s.bySession[sid] : undefined;
  });

  const [tab, setTab] = useState<MemoryTab>((params.get('tab') as MemoryTab) || 'session');
  const [projects, setProjects] = useState<ProjectRow[]>([]);
  const [projectId, setProjectId] = useState<string | null>(params.get('project'));
  const [sessionId, setSessionId] = useState<string | null>(params.get('session'));
  const [entries, setEntries] = useState<MemoryEntry[]>([]);
  const [selectedEntry, setSelectedEntry] = useState<MemoryEntry | null>(null);
  const [query, setQuery] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [conflict, setConflict] = useState(false);
  const [sharedCtx, setSharedCtx] = useState('');
  const [sharedDirty, setSharedDirty] = useState(false);
  const editorRef = useRef<HTMLDivElement | null>(null);

  // 旧深链:?tab=notes 或 ?id → 知识库
  useEffect(() => {
    const t = params.get('tab');
    const id = params.get('id');
    if (t === 'notes' || id) void nav(id ? `/knowledge?id=${id}` : '/knowledge', { replace: true });
  }, [params, nav]);

  useEffect(() => {
    void refreshSessions();
    void ipc.listProjects().then((list) => {
      setProjects(list);
      setProjectId((prev) => prev ?? list[0]?.id ?? null);
    }).catch(() => setProjects([]));
  }, [refreshSessions]);

  useEffect(() => {
    if (!sessionId && sessions.length > 0) setSessionId(sessions[0].id);
  }, [sessions, sessionId]);

  // 地址栏参数变化(侧栏「项目记忆」跳转)时同步视图
  useEffect(() => {
    const sid = params.get('session');
    const pid = params.get('project');
    const t = params.get('tab') as MemoryTab | null;
    if (sid) {
      setSessionId(sid);
      if (!t) setTab('session');
    }
    if (pid) {
      setProjectId(pid);
      if (!t) setTab('project');
    }
    if (t && t in TAB_LABEL) setTab(t);
  }, [params]);

  const scope: MemoryScope = tab === 'project' ? 'project' : tab === 'global' ? 'global' : 'session';
  const ownerId = scope === 'global' ? '' : scope === 'project' ? (projectId ?? '') : (sessionId ?? '');
  const canLoad = scope === 'global' || !!ownerId;

  const selectedProject = useMemo(
    () => projects.find((p) => p.id === projectId) ?? null,
    [projects, projectId],
  );
  const selectedSession = useMemo(
    () => sessions.find((s) => s.id === sessionId) ?? null,
    [sessions, sessionId],
  );

  /** 相似条目提示(A2):只标注「相似」并在悬停时列出对方标题,不自动合并。 */
  const { similar, loadSimilar } = useSimilarEntries(scope, ownerId, canLoad);

  const loadEntries = useCallback(async (opts?: { keepSelection?: boolean }) => {
    if (!canLoad) {
      setEntries([]);
      setSelectedEntry(null);
      return;
    }
    try {
      const list = await ipc.memoryEntriesList({ scope, ownerId });
      setEntries(list);
      void loadSimilar();
      const active = editorRef.current?.contains(document.activeElement);
      setSelectedEntry((prev) => {
        if (opts?.keepSelection && prev) {
          const fresh = list.find((e) => e.id === prev.id) ?? null;
          // 正在编辑时不覆盖草稿,只标记冲突
          if (active && fresh && fresh.updated !== prev.updated) setConflict(true);
          return active ? prev : fresh;
        }
        return list.find((e) => e.status === 'candidate') ?? list[0] ?? null;
      });
      setError(null);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }, [canLoad, scope, ownerId, loadSimilar]);

  useEffect(() => {
    setConflict(false);
    void loadEntries();
  }, [loadEntries]);

  useEffect(() => {
    let unEntry: (() => void) | null = null;
    let unMem: (() => void) | null = null;
    void ipc.onMemoryEntriesChanged(() => void loadEntries({ keepSelection: true })).then((f) => (unEntry = f));
    void ipc.onMemoryChanged(() => void loadEntries({ keepSelection: true })).then((f) => (unMem = f));
    return () => {
      unEntry?.();
      unMem?.();
    };
  }, [loadEntries]);

  // 项目视图:同步共享上下文
  useEffect(() => {
    if (tab !== 'project' || !selectedProject) {
      setSharedCtx('');
      setSharedDirty(false);
      return;
    }
    setSharedCtx(selectedProject.shared_context ?? '');
    setSharedDirty(false);
  }, [tab, selectedProject?.id, selectedProject?.updated]); // eslint-disable-line react-hooks/exhaustive-deps

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return entries;
    return entries.filter(
      (e) => e.title.toLowerCase().includes(q) || e.content.toLowerCase().includes(q),
    );
  }, [entries, query]);
  const candidates = useMemo(() => entries.filter((e) => e.status === 'candidate'), [entries]);

  const createEntry = async () => {
    if (!canLoad) return;
    try {
      const e = await ipc.memoryEntryCreate({
        scope,
        owner_id: ownerId,
        kind: 'fact',
        title: '新记忆',
        content: '在这里写下要长期保留的事实、约定或偏好。',
        source: 'manual',
      });
      await loadEntries();
      setSelectedEntry(e);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const onAccept = async (e: MemoryEntry) => {
    try {
      const next = await ipc.memoryEntrySetStatus(e.id, 'active');
      await loadEntries({ keepSelection: true });
      if (selectedEntry?.id === e.id) setSelectedEntry(next);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const onReject = async (e: MemoryEntry) => {
    try {
      await ipc.memoryEntrySetStatus(e.id, 'rejected');
      await loadEntries();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  /** 批量处理候选:逐条流转状态,失败时保留已成功的部分并提示。 */
  const settleAllCandidates = async (status: 'active' | 'rejected') => {
    if (candidates.length === 0) return;
    if (status === 'rejected') {
      const ok = await uiConfirm({
        title: '拒绝全部候选',
        message: `确认拒绝这 ${candidates.length} 条候选记忆?它们不会进入注入。`,
      });
      if (!ok) return;
    }
    const results = await Promise.allSettled(
      candidates.map((e) => ipc.memoryEntrySetStatus(e.id, status)),
    );
    const failed = results.filter((r) => r.status === 'rejected').length;
    await loadEntries({ keepSelection: true });
    if (failed > 0) setError(`${failed} 条候选处理失败,其余已${status === 'active' ? '接受' : '拒绝'}`);
  };

  const saveSharedContext = async () => {
    if (!selectedProject) return;
    try {
      await ipc.updateProjectContext(selectedProject.id, sharedCtx.trim() || null);
      setProjects((prev) => prev.map((p) => (p.id === selectedProject.id
        ? { ...p, shared_context: sharedCtx.trim() || null, updated: new Date().toISOString() }
        : p)));
      setSharedDirty(false);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const graphScope: MemoryScope = sessionId ? 'session' : projectId ? 'project' : 'global';
  const graphOwner = graphScope === 'session' ? (sessionId ?? '') : graphScope === 'project' ? (projectId ?? '') : '';

  /** 导出当前作用域(JSON 完整包含条目 + 关系,按 dedupe_key 可合并回去)。 */
  const exportScope = async () => {
    if (!canLoad) return;
    try {
      const bundle = await ipc.memoryExport(scope, ownerId);
      const blob = new Blob([JSON.stringify(bundle, null, 2)], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `memory-${scope}-${ownerId || 'global'}.json`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const importScope = async (file: File) => {
    if (!canLoad) return;
    try {
      const bundle = JSON.parse(await file.text()) as ipc.MemoryBundle;
      const n = await ipc.memoryImport(scope, ownerId, bundle, true);
      await loadEntries();
      setError(null);
      setNotice(`已合并导入 ${n} 条记忆`);
      setTimeout(() => setNotice(null), 2600);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };
  return (
    <div className="mc-page">
      <MemoryTabs
        tab={tab}
        onTab={(t) => {
          setTab(t);
          setSelectedEntry(null);
          setQuery('');
        }}
        total={entries.length}
        candidates={candidates.length}
        canLoad={canLoad}
        onRefresh={() => void loadEntries()}
        onExport={() => void exportScope()}
        onImportFile={(f) => void importScope(f)}
        onNew={() => void createEntry()}
      />

      {error && <div className="mc-error">{error}</div>}
      {notice && <div className="mc-notice">{notice}</div>}

      <div className="mc-body">
        <ScopeNav
          tab={tab}
          projects={projects}
          projectId={projectId}
          sessions={sessions}
          sessionId={sessionId}
          onProject={(id) => { setProjectId(id); setSelectedEntry(null); }}
          onSession={(id) => { setSessionId(id); setSelectedEntry(null); }}
        />

        {/* 中:候选收件箱 + 条目列表 / 图谱 */}
        <main className="mc-main">
          {tab === 'graph' ? (
            <GraphView scope={graphScope} ownerId={graphOwner} />
          ) : (
            <>
              {tab === 'project' && selectedProject && (
                <SharedContextCard
                  value={sharedCtx}
                  dirty={sharedDirty}
                  onChange={(v) => { setSharedCtx(v); setSharedDirty(true); }}
                  onSave={() => void saveSharedContext()}
                />
              )}

              <MemoryListHeader
                query={query}
                resultCount={filtered.length}
                candidates={candidates}
                onQuery={setQuery}
                onSelect={(e) => { setSelectedEntry(e); setConflict(false); }}
                onAccept={(e) => void onAccept(e)}
                onReject={(e) => void onReject(e)}
                onSettleAll={(status) => void settleAllCandidates(status)}
              />

              <EntryList
                entries={filtered}
                similar={similar}
                selectedId={selectedEntry?.id ?? null}
                onSelect={(e) => { setSelectedEntry(e); setConflict(false); }}
                onTogglePin={(e) => {
                  const next = !e.pinned;
                  setEntries((prev) => prev.map((x) => (x.id === e.id ? { ...x, pinned: next } : x)));
                  void ipc.memoryEntryUpdate({ id: e.id, pinned: next })
                    .then((fresh) => {
                      setEntries((prev) => prev.map((x) => (x.id === fresh.id ? fresh : x)));
                      setSelectedEntry((cur) => (cur?.id === fresh.id ? fresh : cur));
                    })
                    .catch((err) => setError(err instanceof Error ? err.message : String(err)));
                }}
                emptyText={canLoad ? '这个作用域还没有记忆' : '先选择左侧的项目 / 会话'}
              />
            </>
          )}
        </main>

        {/* 右:条目编辑 */}
        <section className="mc-side" ref={editorRef}>
          {selectedEntry ? (
            <EntryEditor
              entry={selectedEntry}
              projectId={selectedProject?.id ?? (selectedSession?.project_id ?? null)}
              conflict={conflict}
              onReload={() => {
                setConflict(false);
                void loadEntries();
              }}
              onSaved={(fresh) => {
                setConflict(false);
                setSelectedEntry(fresh);
                setEntries((prev) => prev.map((x) => (x.id === fresh.id ? fresh : x)));
              }}
              onDeleted={() => {
                setSelectedEntry(null);
                void loadEntries();
              }}
              onOpenSession={(sid) => { void nav(sessionOpenPath(sid)); }}
            />
          ) : (
            <div className="mc-empty">
              <IconBrain size={32} strokeWidth={1} />
              <span>{tab === 'graph' ? '知识图谱在中间区域编辑' : '选择一条记忆查看 / 编辑'}</span>
              {tab !== 'graph' && canLoad && (
                <button type="button" className="btn ghost" onClick={() => void createEntry()}>
                  新建记忆
                </button>
              )}
            </div>
          )}
        </section>
      </div>

      {/* 底部:注入预览(以当前会话为口径) */}
      {sessionId && tab !== 'graph' && (
        <InjectPreview
          sessionId={sessionId}
          strategy={selectedSession?.memory_injection_strategy ?? 'hybrid'}
        />
      )}
      {!sessionId && memoryBody && (
        <div className="mc-nav-note">会话记忆正文已加载,但还没有可预览的会话。</div>
      )}
    </div>
  );
}
