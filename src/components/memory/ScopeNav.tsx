import type { ProjectRow, SessionRow } from '../../lib/ipc';
import { IconBrain } from '../icons';
import type { MemoryTab } from './MemoryTabs';

interface Props {
  tab: MemoryTab;
  projects: ProjectRow[];
  projectId: string | null;
  sessions: SessionRow[];
  sessionId: string | null;
  onProject: (id: string) => void;
  onSession: (id: string) => void;
}

/** 记忆中心左栏:按视图列出作用域(全局 / 项目 / 会话)。 */
export function ScopeNav({
  tab, projects, projectId, sessions, sessionId, onProject, onSession,
}: Props) {
  const empty =
    (tab === 'project' && projects.length === 0) || (tab === 'session' && sessions.length === 0);
  return (
    <aside className="mc-nav">
      {tab === 'global' && (
        <button type="button" className="mc-nav-item on">
          <IconBrain size={14} /> 全局记忆
        </button>
      )}
      {tab === 'project' && projects.map((p) => (
        <button
          key={p.id}
          type="button"
          className={`mc-nav-item${p.id === projectId ? ' on' : ''}`}
          title={p.path}
          onClick={() => onProject(p.id)}
        >
          {p.name}
        </button>
      ))}
      {tab === 'session' && sessions.map((s) => (
        <button
          key={s.id}
          type="button"
          className={`mc-nav-item${s.id === sessionId ? ' on' : ''}`}
          title={s.project_id
            ? `项目: ${projects.find((p) => p.id === s.project_id)?.name ?? s.project_id}`
            : '未归类'}
          onClick={() => onSession(s.id)}
        >
          {s.title || '(未命名会话)'}
        </button>
      ))}
      {tab !== 'graph' && tab !== 'global' && empty && (
        <div className="mc-nav-note">{tab === 'project' ? '还没有项目' : '还没有会话'}</div>
      )}
    </aside>
  );
}
