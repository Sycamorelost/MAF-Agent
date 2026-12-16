import { useCallback, useState, type ReactNode } from 'react';
import type { Dispatch, SetStateAction } from 'react';
import Composer from '../../components/composer/Composer';
import AttachmentCenterPicker from '../../components/composer/AttachmentCenterPicker';
import * as ipc from '../../lib/ipc';
import type { AttachmentMeta, ChatMode, SessionRow } from '../../lib/ipc';
import type { QuoteRef } from '../../lib/quote';
import type { SkippedFile } from '../../lib/attachmentDrop';
import { mergeAttachmentDraft } from '../../lib/attachmentDraft';

interface ChatComposerAreaProps {
  sessionId: string;
  session: SessionRow | undefined;
  current: { providerId: string; model: string } | null;
  compactTools: boolean;
  composerText: string;
  setComposerText: Dispatch<SetStateAction<string>>;
  pendingAttachments: AttachmentMeta[];
  setPendingAttachments: Dispatch<SetStateAction<AttachmentMeta[]>>;
  setPendingImages: Dispatch<SetStateAction<Record<string, string>>>;
  quotes: QuoteRef[];
  setQuotes: Dispatch<SetStateAction<QuoteRef[]>>;
  onPickFiles: (files: File[], notice?: string, rejected?: SkippedFile[]) => void;
  onRemoveAttachment: (index: number) => void;
  /** 运行模式(Chat / Task):Chat 不接触本机,Task 放开全量工具 */
  mode: ChatMode;
  sending: boolean;
  searching: boolean;
  onSend: () => void;
  onCancel: () => void;
  onRecall: () => void;
  onToggleWebSearch: () => void;
  setError: (msg: string) => void;
  /** 用户主动发送:恢复「跟随到底部」 */
  onResumeFollow: () => void;
  onOpenModelSwitch: () => void;
  onChangeMode: (mode: ChatMode) => void;
  /** 发送区前置槽(置于模型选择器左侧,如「回到最新进度」) */
  leadingSlot?: ReactNode;
}

/** 会话页输入区:输入框 + 联网/思考控件 + 附件中心导入选择器。 */
export function ChatComposerArea({
  sessionId,
  session,
  current,
  compactTools,
  composerText,
  setComposerText,
  pendingAttachments,
  setPendingAttachments,
  setPendingImages,
  quotes,
  setQuotes,
  onPickFiles,
  onRemoveAttachment,
  mode,
  sending,
  searching,
  onSend,
  onCancel,
  onRecall,
  onToggleWebSearch,
  setError,
  onResumeFollow,
  onOpenModelSwitch,
  onChangeMode,
  leadingSlot,
}: ChatComposerAreaProps) {
  /** 从附件中心导入的选择器开关 */
  const [centerPickerOpen, setCenterPickerOpen] = useState(false);
  /**
   * 小窗紧凑态只保留「附件 + 模型」:联网、思考强度不渲染,
   * 对应默认值即联网关闭、思考关闭。子代理由任务自动编排,输入区不再提供智能体按钮。
   */
  const showFullTools = !compactTools;

  /** 附件中心导入完成:追加待发区;图片补读 data URL 供视觉模型使用 */
  const handleCenterImported = useCallback(
    async (metas: AttachmentMeta[]) => {
      setPendingAttachments((prev) => mergeAttachmentDraft(prev, metas));
      const imgs: Record<string, string> = {};
      for (const m of metas) {
        if (m.kind !== 'image') continue;
        try {
          imgs[m.path] = await ipc.readAttachmentData(m.path);
        } catch {
          // 忽略读取失败:图片仍以占位形式随消息发送
        }
      }
      if (Object.keys(imgs).length > 0) {
        setPendingImages((prev) => ({ ...prev, ...imgs }));
      }
    },
    [setPendingAttachments, setPendingImages],
  );

  return (
    <>
      <Composer
        value={composerText}
        onChange={setComposerText}
        onSend={() => {
          // 用户主动发送:恢复「跟随到底部」
          onResumeFollow();
          onSend();
        }}
        disabled={sending || searching}
        variant="docked"
        sending={sending}
        onStop={onCancel}
        iconOnlyTools={compactTools}
        attachments={pendingAttachments}
        onPickFiles={onPickFiles}
        onRemoveAttachment={onRemoveAttachment}
        onOpenAttachmentCenter={() => setCenterPickerOpen(true)}
        quotes={quotes}
        onRemoveQuote={(qid) => setQuotes((prev) => prev.filter((q) => q.id !== qid))}
        onRecall={onRecall}
        // M5 修复:compactTools 时 webSearch 仍传递状态,但 onToggle 为 undefined(只读 chip)
        webSearch={session?.web_search_enabled ?? false}
        onToggleWebSearch={showFullTools ? onToggleWebSearch : undefined}
        // 小窗(compactTools)锁死 chat 模式:不传 mode,彻底隐藏切换器
        mode={showFullTools ? { value: mode, onChange: onChangeMode } : null}
        model={{
          name: current ? current.model : '未配置模型',
          full: current ? `${current.providerId}/${current.model}` : '未配置模型',
          ready: !!current,
          onOpen: onOpenModelSwitch,
        }}
        leadingSlot={leadingSlot}
      />
      {centerPickerOpen && (
        <AttachmentCenterPicker
          sessionId={sessionId}
          onClose={() => setCenterPickerOpen(false)}
          onImported={(metas) => void handleCenterImported(metas)}
          onError={setError}
        />
      )}
    </>
  );
}
