//! 统一的「打开会话」入口。
//!
//! 该会话若保存过分屏布局(≥2 个面板),直接回到工作区原样恢复并激活它所在面板;
//! 否则进普通会话页。侧栏、归档、搜索、记忆库、附件中心的会话入口都走这里,
//! 保证「下次进入该会话仍是上次的分屏状态」在各入口一致。

import { useWorkspaceStore } from '../../stores/workspace';
import { sessionPath } from '../workbench';

/** 返回该会话应跳转的路径(会顺带恢复工作区分屏记忆)。 */
export function sessionOpenPath(id: string): string {
  return useWorkspaceStore.getState().restoreForSession(id) ? '/workspace' : sessionPath(id);
}
