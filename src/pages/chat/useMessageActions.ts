import { useCallback } from 'react';
import type { Dispatch, SetStateAction } from 'react';
import type { BubbleMessage } from '../../components/MessageBubble';
import { useMessagesStore } from '../../stores/messages';
import { useMemoryStore } from '../../stores/memory';
import * as ipc from '../../lib/ipc';
import type { AttachmentMeta } from '../../lib/ipc';
import { useEditResend } from './attachments';
import type { RunChatStream } from './useChatStream';
import { uiConfirm } from '../../components/confirmService';
import { firstLineTitle, sourceLine } from './messageSink';

interface MessageActionsParams {
  sessionId: string | undefined;
  setComposerText: Dispatch<SetStateAction<string>>;
  setPendingAttachments: Dispatch<SetStateAction<AttachmentMeta[]>>;
  setPendingImages: Dispatch<SetStateAction<Record<string, string>>>;
  setError: (msg: string | null) => void;
  showToast: (msg: string) => void;
  forkAndReload: (msgId: number) => Promise<void>;
  runStream: RunChatStream;
  rebuildHistory: () => { role: string; content: string }[];
  retryTarget: BubbleMessage | null;
  setRetryTarget: Dispatch<SetStateAction<BubbleMessage | null>>;
}

/** 消息操作(引用/编辑重发/删除/重新生成/换模型重试)与来源/钉入记忆的写入动作。 */
export function useMessageActions({
  sessionId, setComposerText, setPendingAttachments, setPendingImages,
  setError, showToast, forkAndReload, runStream, rebuildHistory, retryTarget, setRetryTarget,
}: MessageActionsParams) {
  const remove = useMessagesStore((s) => s.remove);
  const isStreaming = useMessagesStore((s) => s.isStreaming);
  const loadMemory = useMemoryStore((s) => s.load);

  // ---------- 消息操作(useCallback 稳定引用,配合 MessageList memo) ----------
  const onEditResend = useEditResend({
    sessionId, setComposerText, setPendingAttachments, setPendingImages, forkAndReload,
  });
  const onDelete = useCallback(
    async (id: number) => {
      if (!sessionId) return;
      // 应用内确认:先确认后删除(原生 confirm 在 WebView 下时序不可靠)
      if (
        !(await uiConfirm({
          title: '删除消息',
          message: '删除该条消息?此操作不可撤销。',
          danger: true,
          confirmText: '删除',
        }))
      )
        return;
      await remove(sessionId, id);
    },
    [sessionId, remove],
  );
  const onRegenerate = useCallback(
    async (msg: BubbleMessage) => {
      if (!sessionId) return;
      // P0-3:流式期间禁止重新生成 —— busy 守卫,避免 cancelRef 被覆盖导致旧请求失控
      if (isStreaming(sessionId)) { showToast('请等待当前回复生成完毕'); return; }
      // F4:分叉替代物理删除;新分支可见历史 = 该 AI 消息之前的前缀
      await forkAndReload(msg.id);
      // 用新分支的最新历史重发(无新用户消息);错误已写入 run store
      await runStream(rebuildHistory()).catch(() => {});
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [sessionId, forkAndReload, runStream, isStreaming, showToast],
  );
  /** 选定模型后:从该条 AI 消息处分叉并以新模型重发;取消弹窗 = 仅 setRetryTarget(null)。 */
  const onPickRetryModel = useCallback(
    async (providerId: string, model: string) => {
      const msg = retryTarget;
      setRetryTarget(null);
      if (!sessionId || !msg) return;
      // P0-3:流式期间禁止换模型重试
      if (isStreaming(sessionId)) { showToast('请等待当前回复生成完毕'); return; }
      // F4:分叉替代物理删除
      await forkAndReload(msg.id);
      await runStream(rebuildHistory(), null, { providerId, model }).catch(() => {});
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [sessionId, retryTarget, forkAndReload, runStream, isStreaming, showToast],
  );

  // ---------- 来源存入记忆(写入 memory.md「资料」节) ----------
  const onSaveSources = useCallback(
    async (sources: ipc.SourceItem[]) => {
      if (!sessionId) return;
      const lines = sources
        .map((s) => `- [${s.title || s.url}](${s.url})${s.snippet ? ` — ${s.snippet}` : ''}`)
        .join('\n');
      try {
        await ipc.appendMemory(sessionId, lines);
        await loadMemory(sessionId);
      } catch (e) {
        setError(`存入记忆失败:${e instanceof Error ? e.message : String(e)}`);
      }
    },
    [sessionId, loadMemory],
  );
  /** F8:一键钉入记忆(写入指定节,快照 note=pin_message) */
  const onPin = useCallback(
    async (content: string, section: string) => {
      if (!sessionId) return;
      try {
        await ipc.appendMemory(sessionId, content, section);
        await loadMemory(sessionId);
        showToast(`已钉入「${section}」`);
      } catch (e) {
        setError(`钉入记忆失败:${e instanceof Error ? e.message : String(e)}`);
      }
    },
    [sessionId, loadMemory, showToast],
  );

  // ---------- P0-4 消息沉淀:存为笔记 / 建为任务 ----------
  /** 「存为笔记」:消息正文落成一条新笔记,正文头部带来源(会话标题 + 消息时间),来源可追溯。 */
  const onSaveAsNote = useCallback(
    async (msg: BubbleMessage) => {
      if (!sessionId || !msg.content.trim()) return;
      // 会话标题从 sessions 列表取;取不到就用 sessionId 兜底,不阻塞主流程
      const sessionTitle =
        (await ipc
          .listSessions()
          .then((rows) => rows.find((r) => r.id === sessionId)?.title)
          .catch(() => undefined)) ?? sessionId;
      const title = firstLineTitle(msg.content, '来自会话的消息');
      const header = sourceLine({
        sessionTitle,
        createdAt: msg.created,
        role: msg.role,
      });
      const body = `${header}\n\n${msg.content}`;
      try {
        await ipc.notesSave(null, title, [], body);
        showToast(`已存为笔记:${title}`);
      } catch (e) {
        setError(`存为笔记失败:${e instanceof Error ? e.message : String(e)}`);
      }
    },
    [sessionId, showToast, setError],
  );

  /** 「建为任务」:消息正文作为任务 goal,标题取首行截断,自动归属当前会话。 */
  const onCreateTask = useCallback(
    async (msg: BubbleMessage) => {
      if (!sessionId || !msg.content.trim()) return;
      const title = firstLineTitle(msg.content, '来自消息的任务');
      // 正文完整入 goal,方便后续回顾;来源会被 tasks.session_id 字段保留
      try {
        await ipc.taskCreate(sessionId, title, msg.content.trim(), 'normal');
        showToast(`已建为任务:${title}`);
      } catch (e) {
        setError(`建为任务失败:${e instanceof Error ? e.message : String(e)}`);
      }
    },
    [sessionId, showToast, setError],
  );

  return {
    onEditResend, onDelete, onRegenerate, onPickRetryModel,
    onSaveSources, onPin,
    onSaveAsNote, onCreateTask,
  };
}
