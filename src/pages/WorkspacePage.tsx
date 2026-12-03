import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  DndContext,
  DragOverlay,
  KeyboardSensor,
  MeasuringStrategy,
  PointerSensor,
  closestCenter,
  pointerWithin,
  useSensor,
  useSensors,
  type CollisionDetection,
  type DragEndEvent,
  type DragStartEvent,
} from '@dnd-kit/core';
import { sortableKeyboardCoordinates } from '@dnd-kit/sortable';
import { getCurrentWindow } from '@tauri-apps/api/window';

import { useWorkspaceStore } from '../stores/workspace';
import { useSessionsStore } from '../stores/sessions';
import { useProvidersStore } from '../stores/providers';
import { cellsOf, layoutById, type LayoutId } from '../lib/workspace/layouts';
import { leavesOf, type SplitEdge } from '../lib/workspace/tree';
import { readComposerDraft, writeComposerDraft } from '../stores/composerDrafts';
import { listProjects, saveAttachmentFromPath, type ProjectRow } from '../lib/ipc';
import { pickDocFile } from '../lib/ipc/window';
import { confirmCloseDoc } from '../lib/workspace/docGuard';
import { uiChoose, uiConfirm } from '../components/confirmService';
import { TabStrip } from '../components/workspace/TabStrip';
import { SplitView } from '../components/workspace/SplitView';
import { PaneView } from '../components/workspace/PaneView';
import { useSessionDrag } from '../components/workspace/useSessionDrag';
import { useWorkspaceDerived } from '../components/workspace/useWorkspaceDerived';
import { WorkspaceDocPicker } from '../components/workspace/WorkspaceDocPicker';
import { perfTracker } from '../lib/perf/marks';

/** md / txt 才进入「分屏阅读」询问;其余格式按附件插入。 */
function classifyPath(path: string): 'doc' | 'other' {
  return /\.(md|markdown|txt|text|log)$/i.test(path) ? 'doc' : 'other';
}

function baseName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

/** 工作区:标签化分栏,可拖拽排序、拖到面板边缘分屏,混排会话与文件阅读器。 */
export default function WorkspacePage() {
  const nav = useNavigate();
  const tree = useWorkspaceStore((s) => s.tree);
  const tabOrder = useWorkspaceStore((s) => s.tabOrder);
  const activeId = useWorkspaceStore((s) => s.activeId);
  const setPreset = useWorkspaceStore((s) => s.setPreset);
  const activate = useWorkspaceStore((s) => s.activate);
  const bindSession = useWorkspaceStore((s) => s.bindSession);
  const openDoc = useWorkspaceStore((s) => s.openDoc);
  const closePane = useWorkspaceStore((s) => s.closePane);
  const autoBindFirst = useWorkspaceStore((s) => s.autoBindFirst);
  const reorderTab = useWorkspaceStore((s) => s.reorderTab);
  const splitWithSession = useWorkspaceStore((s) => s.splitWithSession);
  const movePaneToEdge = useWorkspaceStore((s) => s.movePaneToEdge);
  const resize = useWorkspaceStore((s) => s.resize);
  const openInspector = useWorkspaceStore((s) => s.openInspector);
  const toggleInspector = useWorkspaceStore((s) => s.toggleInspector);
  const bindInspectorSession = useWorkspaceStore((s) => s.bindInspectorSession);

  const sessions = useSessionsStore((s) => s.sessions);
  const create = useSessionsStore((s) => s.create);
  const pruneEmpty = useSessionsStore((s) => s.pruneEmpty);
  const currentProvider = useProvidersStore((s) => s.current);

  const [dragInfo, setDragInfo] = useState<{ paneId: string; label: string } | null>(null);
  const dragRef = useRef<{ paneId: string; type: 'tab' | 'pane' } | null>(null);
  const [notice, setNotice] = useState('');
  const [projects, setProjects] = useState<ProjectRow[]>([]);
  const [attPickerOpen, setAttPickerOpen] = useState(false);
  const noticeTimer = useRef<number | null>(null);

  const flash = useCallback((msg: string) => {
    setNotice(msg);
    if (noticeTimer.current) window.clearTimeout(noticeTimer.current);
    noticeTimer.current = window.setTimeout(() => setNotice(''), 2600);
  }, []);

  useEffect(() => () => {
    if (noticeTimer.current) window.clearTimeout(noticeTimer.current);
  }, []);

  const leaves = useMemo(() => leavesOf(tree), [tree]);
  const paneCount = leaves.length;
  const { paneMap, inspectorSessionIds, inspectorItems, tabs } = useWorkspaceDerived(
    leaves,
    tabOrder,
    sessions,
  );
  /** 侧栏会话拖入工作区的指针高亮状态 */
  const sessDrag = useSessionDrag(bindSession, splitWithSession);

  // 只剩一个已绑定会话的面板时,自动回到该会话的单窗口页;仅剩文档面板不跳转
  useEffect(() => {
    if (paneCount !== 1) return;
    const only = leaves[0];
    if (only.pane.kind !== 'session' || !only.pane.sessionId) return;
    void nav(`/chat/${only.pane.sessionId}`, { replace: true });
  }, [paneCount, leaves, nav]);

  // 项目列表仅用于 `+` 菜单的会话分组;失败时退化为只显示普通会话
  useEffect(() => {
    let alive = true;
    void listProjects()
      .then((list) => {
        if (alive) setProjects(list);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, []);

  const tabSessions = useMemo(
    () => sessions.map((s) => ({ id: s.id, title: s.title, projectId: s.project_id })),
    [sessions],
  );

  // 仅首次挂载时给空面板接入最近会话;之后用户清空就保持空,不反复抢占
  const hydrated = useRef(false);
  useEffect(() => {
    if (hydrated.current || sessions.length === 0) return;
    hydrated.current = true;
    autoBindFirst(sessions[0].id);
  }, [sessions, autoBindFirst]);

  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 4 } }),
    useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates }),
  );

  const collision: CollisionDetection = (args) => {
    const hits = pointerWithin(args);
    if (hits.length > 0) {
      const zones = hits.filter((h) => String(h.id).startsWith('zone:'));
      return zones.length > 0 ? zones : hits;
    }
    return closestCenter(args);
  };

  const onDragStart = (e: DragStartEvent) => {
    const data = e.active.data.current as { paneId?: string; label?: string; type?: 'tab' | 'pane' };
    if (!data?.paneId) return;
    dragRef.current = { paneId: data.paneId, type: data.type === 'pane' ? 'pane' : 'tab' };
    setDragInfo({ paneId: data.paneId, label: data.label ?? '' });
  };

  const onDragEnd = (e: DragEndEvent) => {
    const data = dragRef.current;
    dragRef.current = null;
    setDragInfo(null);
    if (!data || !e.over) return;
    const overId = String(e.over.id);

    if (overId.startsWith('zone:')) {
      const [, paneId, edge] = overId.split(':');
      if (!paneId || !edge) return;
      if (edge === 'center') {
        activate(paneId);
        return;
      }
      movePaneToEdge(data.paneId, paneId, edge as SplitEdge);
      return;
    }
    // 落在另一个标签上 = 排序
    if (data.type === 'tab' && overId !== data.paneId) reorderTab(data.paneId, overId);
  };

  // ---------- 侧栏会话拖入由 useSessionDrag 接管(与 dnd-kit 共用同一套热区) ----------

  // ---------- 文件拖入:md/txt 询问分屏还是插入 ----------
  const insertToDraft = useCallback(
    async (sessionId: string | null, path: string) => {
      if (!sessionId) {
        flash('请先在面板中选择一个会话,再插入文件');
        return;
      }
      try {
        const meta = await saveAttachmentFromPath(sessionId, path);
        const draft = readComposerDraft(sessionId);
        writeComposerDraft(sessionId, {
          text: draft.text,
          attachments: [...draft.attachments, meta],
        });
        window.dispatchEvent(
          new CustomEvent('composer-draft-updated', { detail: { sessionId } }),
        );
        flash(`已插入到「${sessions.find((s) => s.id === sessionId)?.title || '当前会话'}」的输入框`);
      } catch (err) {
        flash(`插入失败:${err instanceof Error ? err.message : String(err)}`);
      }
    },
    [flash, sessions],
  );

  const handleDroppedPath = useCallback(
    async (path: string) => {
      const name = baseName(path);
      if (classifyPath(path) === 'doc') {
        const r = await uiChoose({
          title: '打开文件',
          message: `《${name}》支持分屏阅读。\n\n· 分屏阅读:在工作区新建一个阅读/编辑面板\n· 插入对话框:作为附件插入当前会话的输入框`,
          confirmText: '分屏阅读',
          extraText: '插入对话框',
        });
        if (r === 'confirm') openDoc({ path, name, sessionId: null });
        else if (r === 'extra') {
          const st = useWorkspaceStore.getState();
          const pane = st.activeId ? leavesOf(st.tree).find((n) => n.id === st.activeId) : null;
          await insertToDraft(pane?.pane.sessionId ?? null, path);
        }
        return;
      }
      const st = useWorkspaceStore.getState();
      const pane = st.activeId ? leavesOf(st.tree).find((n) => n.id === st.activeId) : null;
      await insertToDraft(pane?.pane.sessionId ?? null, path);
    },
    [insertToDraft, openDoc],
  );

  useEffect(() => {
    if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return;
    let un: (() => void) | undefined;
    let cancelled = false;
    void getCurrentWindow()
      .onDragDropEvent((event) => {
        if (event.payload.type !== 'drop') return;
        const paths = event.payload.paths ?? [];
        void (async () => {
          for (const p of paths) await handleDroppedPath(p);
        })();
      })
      .then((f) => {
        if (cancelled) f();
        else un = f;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      un?.();
    };
  }, [handleDroppedPath]);

  // ---------- 顶部入口 ----------
  const onOpenFile = async () => {
    try {
      const f = await pickDocFile();
      if (f) openDoc({ path: f.path, name: f.name, sessionId: null });
    } catch (err) {
      flash(`打开文件失败:${err instanceof Error ? err.message : String(err)}`);
    }
  };

  const onNewSession = async () => {
    try {
      const title = `新会话 ${new Date().toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' })}`;
      const modelId = currentProvider ? `${currentProvider.providerId}/${currentProvider.model}` : '';
      void pruneEmpty(60);
      const id = await create(title, modelId, null);
      const active = activeId ? paneMap.get(activeId) : null;
      if (active && active.pane.kind === 'session' && !active.pane.sessionId) {
        bindSession(active.id, id);
      } else if (activeId) {
        splitWithSession(activeId, 'right', id);
      } else {
        flash('工作区没有可用面板');
      }
    } catch (err) {
      flash(`新建会话失败:${err instanceof Error ? err.message : String(err)}`);
    }
  };

  const onPreset = async (layout: LayoutId) => {
    const target = cellsOf(layoutById(layout)).length;
    if (paneCount > target) {
      const ok = await uiConfirm({
        title: '重置布局',
        message: `重置为「${layoutById(layout).label}」会关闭 ${paneCount - target} 个多余面板。\n未保存的文件编辑请先保存。\n\n继续吗?`,
        confirmText: '重置',
        danger: true,
      });
      if (!ok) return;
    }
    setPreset(layout);
  };

  // 关闭面板前先过文件守卫(未保存修改会询问);TabStrip 与面板 × 都走这里
  const closePaneGuarded = useCallback(
    async (id: string) => {
      if (await confirmCloseDoc(id)) closePane(id);
    },
    [closePane],
  );

  const dragging = !!dragInfo || !!sessDrag;

  return (
    <div className="wsp">
      <TabStrip
        tabs={tabs}
        activeId={activeId}
        layout={null}
        sessions={tabSessions}
        projects={projects}
        onActivate={activate}
        onClose={(id) => void closePaneGuarded(id)}
        onOpenFromCenter={() => setAttPickerOpen(true)}
        onOpenFromComputer={() => void onOpenFile()}
        onNewSession={() => void onNewSession()}
        onPickSession={(sid) => activeId && bindSession(activeId, sid)}
        onPreset={(id) => void onPreset(id)}
        inspectorItems={inspectorItems}
        onOpenInspector={(paneId) => {
          const t0 = performance.now();
          openInspector(paneId);
          activate(paneId);
          // 与旧侧边栏检查器保持同一性能埋点口径(§9.2 panel.toggle)
          requestAnimationFrame(() =>
            perfTracker.record('panel.toggle', performance.now() - t0),
          );
        }}
      />

      <div className="wsp-body">
        <DndContext
          sensors={sensors}
          collisionDetection={collision}
          measuring={{ droppable: { strategy: MeasuringStrategy.Always } }}
          onDragStart={onDragStart}
          onDragEnd={onDragEnd}
          onDragCancel={() => {
            dragRef.current = null;
            setDragInfo(null);
          }}
        >
          <SplitView
            node={tree}
            activeId={activeId}
            onResize={resize}
            renderPane={(node) => (
              <PaneView
                node={node}
                active={node.id === activeId}
                compact={paneCount > 1}
                dragging={dragging}
                hoverZone={sessDrag?.zone ?? null}
                sessions={sessions}
                inspectorOpen={
                  !!node.pane.sessionId && inspectorSessionIds.has(node.pane.sessionId)
                }
                onToggleInspector={() => toggleInspector(node.id)}
                onBindInspector={(sid) => bindInspectorSession(node.id, sid)}
                onActivate={() => activate(node.id)}
                onBind={(sid) => bindSession(node.id, sid)}
                onClose={() => void closePaneGuarded(node.id)}
              />
            )}
          />
          <DragOverlay dropAnimation={null}>
            {dragInfo ? <div className="wsp-drag-chip">{dragInfo.label || '面板'}</div> : null}
          </DragOverlay>
        </DndContext>
      </div>

      {sessDrag && (
        <div
          className="wsp-drag-chip is-ghost"
          style={{ left: sessDrag.x + 12, top: sessDrag.y + 12 }}
        >
          {sessDrag.title || '会话'}
        </div>
      )}

      {notice && <div className="wsp-toast">{notice}</div>}

      {attPickerOpen && (
        <WorkspaceDocPicker
          sessionId={(activeId ? paneMap.get(activeId) : null)?.pane.sessionId ?? ''}
          onClose={() => setAttPickerOpen(false)}
          onOpen={(entry) =>
            openDoc({ path: entry.meta.path, name: entry.meta.name, sessionId: entry.session_id })}
          onError={flash}
        />
      )}
    </div>
  );
}
