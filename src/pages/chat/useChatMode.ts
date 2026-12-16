import { useCallback } from 'react';
import { useChatRunsStore } from '../../stores/chatRuns';
import { useSessionsStore } from '../../stores/sessions';
import { resolveMode, useModeStore } from '../../stores/mode';
import * as ipc from '../../lib/ipc';
import { isAbsolutePath } from '../../components/sidebar/utils';
import type { ChatMode, SessionRow } from '../../lib/ipc';

/**
 * 无工作区时切到 Task:先让用户选目录,复用同路径项目或新建一个再绑定。
 * 用户取消或路径非法返回 false,调用方据此保持原模式不切换。
 */
async function bindWorkspace(sessionId: string): Promise<boolean> {
  const picked = await ipc.fsPickWorkspaceDir().catch(() => null);
  if (!picked) return false;
  // 去掉 Windows 长路径前缀;只接受绝对路径
  const path = picked.replace(/^\\\\\?\\/, '');
  if (!isAbsolutePath(path)) return false;
  const projects = await ipc.listProjects().catch(() => []);
  const existing = projects.find((p) => p.path === path);
  const projectId = existing ? existing.id : (await ipc.createProject('', path)).id;
  await useSessionsStore.getState().setProject(sessionId, projectId);
  return true;
}

/**
 * 会话运行模式(V50):显式选择 > 会话已存值 > 按是否绑定工作区推断。
 * 切换先落内存即时反馈,再写库;写库失败回滚并提示(工具闸门以库为准)。
 * 无工作区切 Task 会先弹目录选择,取消则不切换。
 */
export function useChatMode(sessionId: string | undefined, session: SessionRow | undefined) {
  const selected = useModeStore((s) => (sessionId ? s.bySession[sessionId] : undefined));
  const mode: ChatMode = selected ?? resolveMode(session?.mode, !!session?.project_id);
  const hasWorkspace = !!session?.project_id;
  const changeMode = useCallback(
    async (next: ChatMode) => {
      if (!sessionId || next === mode) return;
      if (next === 'task' && !hasWorkspace) {
        try {
          if (!(await bindWorkspace(sessionId))) return;
        } catch {
          useChatRunsStore.getState().setError(sessionId, '选择工作区失败，未切换到 Task 模式');
          return;
        }
      }
      useModeStore.getState().set(sessionId, next);
      try {
        await useSessionsStore.getState().setMode(sessionId, next);
      } catch {
        useModeStore.getState().set(sessionId, mode);
        useChatRunsStore.getState().setError(sessionId, '模式切换未保存，请重试');
      }
    },
    [sessionId, mode, hasWorkspace],
  );
  /**
   * 计划模式(D-05):只读闸门开关。仅在 Task 模式下有意义,
   * 写库成功后才更新界面;失败保留原状态并提示。
   */
  const planMode = !!session?.plan_mode;
  const changePlanMode = useCallback(
    async (next: boolean) => {
      if (!sessionId || next === planMode) return;
      try {
        await useSessionsStore.getState().setPlanMode(sessionId, next);
      } catch {
        useChatRunsStore.getState().setError(sessionId, '计划模式切换未保存，请重试');
      }
    },
    [sessionId, planMode],
  );
  return { mode, changeMode, planMode, changePlanMode };
}
