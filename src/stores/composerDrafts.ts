//! 会话输入框草稿(文本 + 待发附件)的内存暂存。
//!
//! 路由切换(如去附件中心再返回)与同一路由内换会话都会重挂/复用 ChatPage,
//! 草稿不能跟着组件状态消失;附件元数据很小,图片 data URL 不在此保存,
//! 恢复时由调用方按需重读。

import type { AttachmentMeta } from '../lib/ipc';

export interface ComposerDraft {
  text: string;
  attachments: AttachmentMeta[];
}

const EMPTY: ComposerDraft = { text: '', attachments: [] };
const drafts = new Map<string, ComposerDraft>();

/** 读取某会话的草稿;没有则返回空草稿(调用方可安全展开)。 */
export function readComposerDraft(sessionId: string | undefined): ComposerDraft {
  if (!sessionId) return EMPTY;
  return drafts.get(sessionId) ?? EMPTY;
}

/** 保存草稿;文本与附件都为空时删除,避免长期占用内存。 */
export function writeComposerDraft(sessionId: string | undefined, draft: ComposerDraft): void {
  if (!sessionId) return;
  if (!draft.text && draft.attachments.length === 0) {
    drafts.delete(sessionId);
    return;
  }
  drafts.set(sessionId, draft);
}
