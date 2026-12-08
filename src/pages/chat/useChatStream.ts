import { useCallback } from 'react';
import type { AgentTemplate, ChatMode, ReasoningCapability, SourceItem } from '../../lib/ipc';
import { useMessagesStore } from '../../stores/messages';
import { useChatRunsStore } from '../../stores/chatRuns';
import { runChatStream } from './chatRuntime';

/** 一次流式发送的入参:历史 + 可选来源 + 可选仅本次生效的模型覆盖。 */
export type RunChatStream = (
  history: { id?: number; role: string; content: string; images?: string[] }[],
  sources?: SourceItem[] | null,
  modelOverride?: { providerId: string; model: string },
) => Promise<void>;

interface ChatStreamParams {
  sessionId: string | undefined;
  current: { providerId: string; model: string } | null;
  agent: AgentTemplate | null;
  thinkCap: ReasoningCapability | null;
  mode: ChatMode;
}

/** 薄适配层:模型兜底后交给模块级 runtime,生成不再绑定组件生命周期。 */
export function useChatStream({
  sessionId, current, agent, thinkCap, mode,
}: ChatStreamParams): RunChatStream {
  return useCallback(
    async (history, sources, modelOverride) => {
      if (!sessionId) return;
      const eff = modelOverride ?? current;
      if (!eff) {
        useMessagesStore.getState().endStreaming(sessionId);
        useChatRunsStore.getState().finish(sessionId);
        useChatRunsStore.getState().setError(sessionId, '请先在右上角配置 API Key 并选择模型');
        return;
      }
      await runChatStream({
        sessionId, providerId: eff.providerId, model: eff.model,
        history, sources, agent, thinkCap, mode,
      });
    },
    [sessionId, current, agent, thinkCap, mode],
  );
}
