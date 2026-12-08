//! 输入框草稿状态:文本 / 附件 / 图片预览 + 会话切换恢复 + 工作区插入同步。
//!
//! 草稿的「读、写、恢复、外部更新」只此一份实现;ChatPage 不再自己拼这套副作用。

import { useEffect, useRef, useState } from 'react';

import type { AttachmentMeta } from '../../lib/ipc';
import { readComposerDraft, writeComposerDraft } from '../../stores/composerDrafts';
import { loadAttachmentImages } from './attachments';

/** 图片 data URL 可能很大,不放进草稿;恢复附件后按需重读。 */
function reloadImages(
  attachments: AttachmentMeta[],
  apply: (images: Record<string, string>) => void,
): void {
  if (!attachments.some((m) => m.kind === 'image')) return;
  void loadAttachmentImages(attachments).then(apply).catch(() => {});
}

/** 决策续跑:当前不在目标会话时,把续跑文本追加写回该会话草稿。 */
export function appendDraftText(ownerSessionId: string, text: string): void {
  const draft = readComposerDraft(ownerSessionId);
  writeComposerDraft(ownerSessionId, {
    text: draft.text ? `${draft.text}\n\n${text}` : text,
    attachments: draft.attachments,
  });
  window.dispatchEvent(
    new CustomEvent('composer-draft-updated', { detail: { sessionId: ownerSessionId } }),
  );
}

export function useComposerDraftState(sessionId: string | undefined) {
  const initial = readComposerDraft(sessionId);
  const [composerText, setComposerText] = useState(initial.text);
  const [pendingAttachments, setPendingAttachments] = useState<AttachmentMeta[]>(initial.attachments);
  const [pendingImages, setPendingImages] = useState<Record<string, string>>({});
  const draftSidRef = useRef<string | undefined>(sessionId);

  useEffect(() => {
    writeComposerDraft(draftSidRef.current, {
      text: composerText,
      attachments: pendingAttachments,
    });
  }, [composerText, pendingAttachments]);

  // 会话切换:换成目标会话的草稿
  useEffect(() => {
    if (draftSidRef.current === sessionId) return;
    draftSidRef.current = sessionId;
    const draft = readComposerDraft(sessionId);
    setComposerText(draft.text);
    setPendingAttachments(draft.attachments);
    setPendingImages({});
    let alive = true;
    reloadImages(draft.attachments, (imgs) => {
      if (alive) setPendingImages(imgs);
    });
    return () => {
      alive = false;
    };
  }, [sessionId]);

  // 工作区把文件「插入对话框」后广播事件,已挂载的会话页立即刷新草稿
  useEffect(() => {
    if (!sessionId) return;
    const onUpdated = (e: Event) => {
      const detail = (e as CustomEvent).detail as { sessionId?: string } | undefined;
      if (!detail?.sessionId || detail.sessionId !== sessionId) return;
      const draft = readComposerDraft(sessionId);
      setComposerText(draft.text);
      setPendingAttachments(draft.attachments);
      reloadImages(draft.attachments, setPendingImages);
    };
    window.addEventListener('composer-draft-updated', onUpdated);
    return () => window.removeEventListener('composer-draft-updated', onUpdated);
  }, [sessionId]);

  return {
    composerText,
    setComposerText,
    pendingAttachments,
    setPendingAttachments,
    pendingImages,
    setPendingImages,
  };
}
