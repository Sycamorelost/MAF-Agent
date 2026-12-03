//! 当前会话的工作区路径:项目会话 → 项目绑定的本地目录;普通会话 → null。
//!
//! 检查器的终端 cwd、运行页(开发服务器/验证)与计划页(项目画像)都依赖这个值。
//! 从 pages/chat 上移到 lib,供检查器面板与工作区面板共用。

import { useEffect, useState } from 'react';
import { useSessionsStore } from '../stores/sessions';
import { listProjects } from './ipc/projects';

export function useWorkspacePath(sessionId: string | null | undefined): string | null {
  const projectId = useSessionsStore(
    (s) =>
      (s.sessions.find((x) => x.id === sessionId) ?? s.archived.find((x) => x.id === sessionId))
        ?.project_id ?? null,
  );
  const [path, setPath] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    if (!projectId) {
      setPath(null);
      return;
    }
    // 每次都重新取项目列表:项目可能被重命名/改绑目录,不能拿旧缓存当工作区
    void listProjects()
      .then((list) => {
        if (!cancelled) setPath(list.find((p) => p.id === projectId)?.path ?? null);
      })
      .catch(() => {
        if (!cancelled) setPath(null);
      });
    return () => {
      cancelled = true;
    };
  }, [projectId]);

  return path;
}
