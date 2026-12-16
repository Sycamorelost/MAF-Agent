import { useState } from 'react';
import type { NoteMeta, ProjectRow, SessionRow } from '../../lib/ipc';
import { whenLabel } from './utils';
import type { SideSection } from './utils';
import type { ProjectGroup, SelectApi } from './types';
import { IconChevronRight, IconPlus } from '../icons';
import { NavRail } from './NavRail';
import { ProjectListView } from './ProjectList';
import { SectionFlatList } from './SectionFlatList';
import { TimeListView } from './TimeList';
import { SessionRowItem } from './SessionRow';
import { SidebarBatchBar } from './SidebarBatchBar';

/** 批量操作回调(由 useSessionBatch 提供,此处只做透传) */
export interface BatchActions {
  count: number;
  activeCount: number;
  archivedCount: number;
  archive: () => void;
  restore: () => void;
  move: (projectId: string | null) => void;
  remove: () => void;
}

/** 顶部固定区:新对话按钮,全宽胶囊 + 贴顶部 + 右侧与会话区同高 */
export function SidebarHeader({ onNewSession }: { onNewSession: () => void }) {
  return (
    <div className="side-top">
      <button
        type="button"
        className="side-new"
        title="新建会话"
        onClick={onNewSession}
      >
        <IconPlus size={15} />
        <span>新对话</span>
      </button>
    </div>
  );
}

/** 侧栏滚动区:导航 + 项目/会话/记忆库/知识库列表(纯展示,状态与回调由 Sidebar 传入) */
interface Props {
  section: SideSection;
  projects: ProjectRow[];
  projectGroups: ProjectGroup[];
  uncatItems: SessionRow[];
  sessions: SessionRow[];
  /** 已归档会话(V41;单独分组展示) */
  archived: SessionRow[];
  notes: NoteMeta[];
  /** 多选状态与批量操作 */
  sel: SelectApi;
  batch: BatchActions;
  collapsed: Record<string, boolean>;
  projectsExpanded: boolean;
  sessionsOpen: boolean;
  activeId: string | undefined;
  activeProjectId: string | null;
  activeMemorySession: string | null;
  activeNoteId: string | null;
  editingSessionId: string | null;
  editingSessionText: string;
  /** P1-5 / V64:当前选中的标签筛选(null = 不筛选) */
  tagFilter: string | null;
  /** P1-5 / V64:所有可用标签去重列表 */
  allTags: string[];
  /** P1-5 / V64:切换标签筛选(null = 清除) */
  onTagFilterChange: (tag: string | null) => void;
  onToggleProjects: () => void;
  onToggleSessions: () => void;
  onToggleProjectCollapsed: (projectId: string) => void;
  onNewProject: () => void;
  onNewSession: (projectId: string | null) => void;
  onNewNote: () => void;
  onNavigateSession: (id: string) => void;
  onProjectContextMenu: (e: React.MouseEvent, p: ProjectRow) => void;
  onSessionContextMenu: (e: React.MouseEvent, s: SessionRow) => void;
  onSessionStartRename: (s: SessionRow) => void;
  onEditingTextChange: (t: string) => void;
  onCommitRename: () => void;
  onCancelRename: () => void;
  onSelectMemory: (id: string) => void;
  onSelectNote: (id: string) => void;
}

export function SidebarSections({
  section,
  projects,
  projectGroups,
  uncatItems,
  sessions,
  archived,
  notes,
  sel,
  batch,
  collapsed,
  projectsExpanded,
  sessionsOpen,
  activeId,
  activeProjectId,
  activeMemorySession,
  activeNoteId,
  editingSessionId,
  editingSessionText,
  tagFilter,
  allTags,
  onTagFilterChange,
  onToggleProjects,
  onToggleSessions,
  onToggleProjectCollapsed,
  onNewProject,
  onNewSession,
  onNewNote,
  onNavigateSession,
  onProjectContextMenu,
  onSessionContextMenu,
  onSessionStartRename,
  onEditingTextChange,
  onCommitRename,
  onCancelRename,
  onSelectMemory,
  onSelectNote,
}: Props) {
  // 会话分区:项目列表常驻可折叠;无项目时仍显示「会话」分组承载全部会话
  const showSessions = uncatItems.length > 0 || projects.length === 0;
  /** 已归档分组默认折叠;勾选/批量恢复都在此分组内进行 */
  const [archivedOpen, setArchivedOpen] = useState(false);

  return (
    <>
      <NavRail />
      {section === 'chat' && sel.mode && (
        <SidebarBatchBar
          sel={sel}
          count={batch.count}
          activeCount={batch.activeCount}
          archivedCount={batch.archivedCount}
          projects={projects}
          allIds={[...sessions, ...archived].map((s) => s.id)}
          onArchive={batch.archive}
          onRestore={batch.restore}
          onMove={batch.move}
          onRemove={batch.remove}
        />
      )}
      {section === 'chat' && (
        <div className="side-proj-sec">
          <div className="side-sec-head">
            <button
              type="button"
              className="side-sec-toggle"
              aria-expanded={projectsExpanded}
              aria-label={projectsExpanded ? '折叠项目' : '展开项目'}
              onClick={onToggleProjects}
            >
              <IconChevronRight
                size={12}
                className={`chevron${projectsExpanded ? ' down' : ''}`}
              />
              <span className="side-sec-title">项目</span>
              {projects.length > 0 && (
                <span className="side-sec-count">{projects.length}</span>
              )}
            </button>
            <div className="side-head-actions">
              <button
                className="panel-toggle"
                title="新建项目(绑定本地工作文件夹)"
                aria-label="新建项目"
                onClick={onNewProject}
              >
                <IconPlus size={14} />
              </button>
            </div>
          </div>
          {projectsExpanded && (
            <div className="side-list side-proj-list">
              {projects.length === 0 ? (
                <div className="side-empty">
                  还没有项目 ·{' '}
                  <button className="link-btn" onClick={onNewProject}>
                    选择工作文件夹
                  </button>
                </div>
              ) : (
                <ProjectListView
                  projectGroups={projectGroups}
                  collapsed={collapsed}
                  activeId={activeId}
                  activeProjectId={activeProjectId}
                  editingId={editingSessionId}
                  editingText={editingSessionText}
                  sel={sel}
                  onToggleCollapsed={onToggleProjectCollapsed}
                  onNewSessionInProject={onNewSession}
                  onProjectContextMenu={onProjectContextMenu}
                  onSessionNavigate={onNavigateSession}
                  onSessionStartRename={onSessionStartRename}
                  onEditingTextChange={onEditingTextChange}
                  onCommitRename={onCommitRename}
                  onCancelRename={onCancelRename}
                  onSessionContextMenu={onSessionContextMenu}
                />
              )}
            </div>
          )}
        </div>
      )}

      {section === 'chat' && showSessions && (
        <div className="side-sec">
          <div className="side-sec-head">
            <button
              type="button"
              className="side-sec-toggle"
              aria-expanded={sessionsOpen}
              aria-label={sessionsOpen ? '折叠会话' : '展开会话'}
              onClick={onToggleSessions}
            >
              <IconChevronRight
                size={12}
                className={`chevron${sessionsOpen ? ' down' : ''}`}
              />
              <span className="side-sec-title">会话</span>
              {uncatItems.length > 0 && (
                <span className="side-sec-count">{uncatItems.length}</span>
              )}
            </button>
            {/* P1-5 / V64:标签筛选下拉;无标签时不渲染,避免占空间 */}
            {allTags.length > 0 && (
              <select
                className="side-tag-filter"
                value={tagFilter ?? ''}
                onChange={(e) => onTagFilterChange(e.target.value || null)}
                title="按标签筛选会话"
                aria-label="按标签筛选会话"
              >
                <option value="">全部标签</option>
                {allTags.map((t) => (
                  <option key={t} value={t}>{t}</option>
                ))}
              </select>
            )}
          </div>
          {sessionsOpen && (
            <div className="side-list">
              <TimeListView
                sessions={uncatItems}
                activeId={activeId}
                editingId={editingSessionId}
                editingText={editingSessionText}
                sel={sel}
                onSessionNavigate={onNavigateSession}
                onSessionStartRename={onSessionStartRename}
                onEditingTextChange={onEditingTextChange}
                onCommitRename={onCommitRename}
                onCancelRename={onCancelRename}
                onSessionContextMenu={onSessionContextMenu}
              />
            </div>
          )}
        </div>
      )}

      {/* 已归档分组(V41):默认折叠,展开后可查看 / 恢复 / 删除;数据完整保留 */}
      {section === 'chat' && archived.length > 0 && (
        <div className="side-sec">
          <div className="side-sec-head">
            <button
              type="button"
              className="side-sec-toggle"
              aria-expanded={archivedOpen}
              aria-label={archivedOpen ? '折叠已归档' : '展开已归档'}
              onClick={() => setArchivedOpen((v) => !v)}
            >
              <IconChevronRight
                size={12}
                className={`chevron${archivedOpen ? ' down' : ''}`}
              />
              <span className="side-sec-title">已归档</span>
              <span className="side-sec-count">{archived.length}</span>
            </button>
          </div>
          {archivedOpen && (
            <div className="side-list">
              {archived.map((s) => (
                <SessionRowItem
                  key={s.id}
                  session={s}
                  indentClass="side-flat-item"
                  activeId={activeId}
                  editingId={editingSessionId}
                  editingText={editingSessionText}
                  onNavigate={onNavigateSession}
                  onStartRename={onSessionStartRename}
                  onEditingTextChange={onEditingTextChange}
                  onCommitRename={onCommitRename}
                  onCancelRename={onCancelRename}
                  onContextMenu={onSessionContextMenu}
                  selectMode={sel.mode}
                  selected={sel.selected.has(s.id)}
                  onToggleSelect={sel.toggle}
                />
              ))}
            </div>
          )}
        </div>
      )}

      {section === 'memory' && (
        <SectionFlatList
          title="记忆库"
          rows={sessions.map((s) => ({
            id: s.id,
            title: s.title || '未命名会话',
            when: whenLabel(s.updated),
          }))}
          activeId={activeMemorySession}
          emptyText="还没有会话记忆,先去对话页聊一句吧。"
          onSelect={onSelectMemory}
        />
      )}

      {section === 'archive' && (
        <SectionFlatList
          title="已归档会话"
          rows={archived.map((s) => ({
            id: s.id,
            title: s.title || '未命名会话',
            when: whenLabel(s.updated),
          }))}
          activeId={activeId ?? null}
          emptyText="还没有归档的会话。右键任意会话选择「归档会话」即可。"
          onSelect={onNavigateSession}
        />
      )}

      {section === 'knowledge' && (
        <SectionFlatList
          title="知识库"
          rows={notes.map((n) => ({
            id: n.id,
            title: n.title || '未命名笔记',
            when: whenLabel(n.updated),
          }))}
          activeId={activeNoteId}
          emptyText="知识库还是空的,在主区域新建一篇笔记吧。"
          headActions={
            <button
              className="panel-toggle"
              title="新建笔记"
              aria-label="新建笔记"
              onClick={onNewNote}
            >
              <IconPlus size={14} />
            </button>
          }
          onSelect={onSelectNote}
        />
      )}
    </>
  );
}
