//! 引用条与划词工具栏:选中片段最多保留 3 条,超出替换最早一条;
//! 「记住」把选中文本写入当前会话记忆。抽离后 ChatPage 只负责接线。

import { useCallback, useState } from 'react';

import * as ipc from '../../lib/ipc';
import type { MessageRow } from '../../lib/ipc';
import { buildQuote, type QuoteRef } from '../../lib/quote';
import type { ChatSelectionTool } from './useChatSelectionToolbar';

const MAX_QUOTES = 3;

export function useChatQuotes({
  sessionId,
  messages,
  setSelTool,
}: {
  sessionId: string | undefined;
  messages: MessageRow[];
  setSelTool: (tool: ChatSelectionTool | null) => void;
}) {
  const [quotes, setQuotes] = useState<QuoteRef[]>([]);

  /** 引用消息(选区优先):最多保留 3 条,超出替换最早一条。 */
  const onQuote = useCallback((content: string, meta?: { role?: string; createdAt?: string }) => {
    const selected = typeof window !== 'undefined' ? window.getSelection()?.toString().trim() : '';
    const text = selected && selected.length > 0 ? selected : content;
    setQuotes((prev) =>
      [...prev, buildQuote(text, meta?.role ?? 'assistant', meta?.createdAt)].slice(-MAX_QUOTES),
    );
  }, []);

  /** 划词「追问」只引用实际选区;来源消息仅提供角色与时间元数据。 */
  const onSelectionQuote = useCallback(
    (selection: ChatSelectionTool) => {
      const srcMsg =
        selection.msgId != null ? messages.find((m) => m.id === selection.msgId) : undefined;
      setQuotes((prev) =>
        [...prev, buildQuote(selection.text, srcMsg?.role ?? 'assistant', srcMsg?.created)].slice(
          -MAX_QUOTES,
        ),
      );
      setSelTool(null);
    },
    [messages, setSelTool],
  );

  const rememberSelection = useCallback(
    (selection: ChatSelectionTool, notify: (message: string, ttl?: number) => void) => {
      const text = selection.text.trim();
      setSelTool(null);
      if (!text || !sessionId) return;
      void ipc
        .memoryEntryCreate({
          scope: 'session',
          owner_id: sessionId,
          kind: 'fact',
          title: '选中片段',
          content: text.slice(0, 4000),
          source: 'manual',
        })
        .then(() => notify('已记入会话记忆,可在记忆中心编辑', 3200))
        .catch((e) => notify(`记忆失败:${String(e)}`, 5200));
    },
    [sessionId, setSelTool],
  );

  return { quotes, setQuotes, onQuote, onSelectionQuote, rememberSelection };
}
