//! 会话输入框草稿的外部同步:工作区把文件「插入对话框」后广播事件,
//! 已挂载的会话页据此立即刷新草稿(文本 + 待发附件 + 图片预览)。
//! 单独成文件,避免 ChatPage 超出体积守卫。

import { useEffect, type Dispatch, type SetStateAction } from 'react';

import type { AttachmentMeta } from '../../lib/ipc';
import { readComposerDraft } from '../../stores/composerDrafts';

export function useComposerDraftSync(
  sessionId: string | undefined,
  setComposerText: Dispatch<SetStateAction<string>>,
  setPendingAttachments: Dispatch<SetStateAction<AttachmentMeta[]>>,
  setPendingImages: Dispatch<SetStateAction<Record<string, string>>>,
  loadImages: (attachments: AttachmentMeta[]) => Promise<Record<string, string>>,
) {
  useEffect(() => {
    if (!sessionId) return;
    const onUpdated = (e: Event) => {
      const detail = (e as CustomEvent).detail as { sessionId?: string } | undefined;
      if (!detail?.sessionId || detail.sessionId !== sessionId) return;
      const d = readComposerDraft(sessionId);
      setComposerText(d.text);
      setPendingAttachments(d.attachments);
      if (d.attachments.some((m) => m.kind === 'image')) {
        void loadImages(d.attachments)
          .then((imgs) => setPendingImages(imgs))
          .catch(() => {});
      }
    };
    window.addEventListener('composer-draft-updated', onUpdated);
    return () => window.removeEventListener('composer-draft-updated', onUpdated);
  }, [sessionId, setComposerText, setPendingAttachments, setPendingImages, loadImages]);
}
