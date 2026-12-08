import { useEffect, useState } from 'react';
import * as ipc from '../../lib/ipc';

/**
 * 会话绑定项目的本地路径(Task 模式徽标用)。
 * 只在 project_id 变化时查一次项目列表;查不到返回 null,不阻塞会话页。
 */
export function useWorkspacePath(projectId: string | null | undefined): string | null {
  const [path, setPath] = useState<string | null>(null);
  useEffect(() => {
    let alive = true;
    setPath(null);
    if (!projectId) return;
    void ipc
      .listProjects()
      .then((list) => {
        if (alive) setPath(list.find((p) => p.id === projectId)?.path ?? null);
      })
      .catch(() => {
        /* 读取失败只是不显示路径徽标 */
      });
    return () => {
      alive = false;
    };
  }, [projectId]);
  return path;
}
