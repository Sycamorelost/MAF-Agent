import { useCallback } from 'react';
import * as ipc from '../../lib/ipc';
import type { BubbleMessage } from '../../components/MessageBubble';

/**
 * N2「从这里重来」:把工作区文件恢复到该条消息之前最近的检查点。
 *
 * 检查点由每轮生成结束时的自动快照产生(仅包含被写工具改动过的文件);
 * 恢复前需用户确认,冲突(检查点之后的外部修改)由后端中止并返回文件列表。
 */
export function useCheckpointRestore(
  sessionId: string | undefined,
  branchId: string | undefined,
  showToast: (message: string, duration?: number) => void,
) {
  return useCallback(
    async (msg: BubbleMessage) => {
      if (!sessionId || msg.id === undefined) return;
      if (
        !window.confirm(
          '将把工作区文件恢复到这条消息之前的状态(该轮之后新建的文件会被移除,外部修改会中止恢复),继续?',
        )
      ) {
        return;
      }
      try {
        const r = await ipc.checkpointRestoreToMessage(sessionId, branchId, msg.id);
        if (!r) {
          showToast('这条消息之前没有可回滚的文件改动', 3600);
          return;
        }
        const skipped = r.skipped.length ? `,${r.skipped.length} 个文件失败` : '';
        showToast(`已恢复 ${r.restored} 个文件${r.deleted ? `,移除 ${r.deleted} 个` : ''}${skipped}`, 4200);
      } catch (e) {
        showToast(`恢复失败:${e instanceof Error ? e.message : String(e)}`, 4800);
      }
    },
    [sessionId, branchId, showToast],
  );
}
