import { useState } from 'react';
import * as ipc from '../../lib/ipc';
import { renameSession } from '../../lib/ipc/session';
import type { ProjectRow, SessionRow } from '../../lib/ipc';

/** 侧栏会话 / 项目重命名与编辑态(从 Sidebar 拆出)。 */
export function useSidebarRename(refreshProjects: () => void) {
  const [editingSessionId, setEditingSessionId] = useState<string | null>(null);
  const [editingSessionText, setEditingSessionText] = useState('');
  const [renamingProject, setRenamingProject] = useState<ProjectRow | null>(null);

  const startRenameSession = (s: SessionRow) => {
    setEditingSessionId(s.id);
    setEditingSessionText(s.title || '未命名会话');
  };
  const commitRenameSession = async () => {
    if (!editingSessionId) return;
    const t = editingSessionText.trim() || '未命名会话';
    try {
      await renameSession(editingSessionId, t);
    } catch {
      /* ignore */
    }
    setEditingSessionId(null);
  };
  const cancelRenameSession = () => setEditingSessionId(null);

  const startRenameProject = (p: ProjectRow) => setRenamingProject(p);
  const confirmRenameProject = (name: string) => {
    const p = renamingProject;
    setRenamingProject(null);
    if (!p || !name.trim() || name === p.name) return;
    void ipc.renameProject(p.id, name.trim()).then(() => refreshProjects());
  };

  return {
    editingSessionId,
    editingSessionText,
    setEditingSessionText,
    renamingProject,
    setRenamingProject,
    startRenameSession,
    commitRenameSession,
    cancelRenameSession,
    startRenameProject,
    confirmRenameProject,
  };
}
