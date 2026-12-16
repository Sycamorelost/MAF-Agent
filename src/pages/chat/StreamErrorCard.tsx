//! M6:流式错误内联恢复卡片。
//! 替代原来仅一行 toast 的错误提示,提供三个动作:
//!   1. 重试此轮(以原模型重发上一轮用户消息);
//!   2. 换模型重试(打开模型选择对话框);
//!   3. 复制已生成内容(把截断前已落库的 assistant 正文复制到剪贴板)。

import type { MessageRow } from '../../lib/ipc';

interface Props {
  error: string;
  /** 会话内最后一条 assistant 消息(含已生成的部分内容,可能 partial=true) */
  lastAssistant: MessageRow | undefined;
  /** 关闭卡片(用户已了解错误) */
  onDismiss: () => void;
  /** 重试此轮:以原模型重发上一轮 */
  onRetrySame: () => void;
  /** 换模型重试:打开模型选择对话框 */
  onRetryModel: () => void;
}

/** 从 assistant 消息行提取可复制的正文(去掉 maf-tool 围栏块,避免噪音)。 */
function extractContent(msg: MessageRow): string {
  return msg.content.replace(/```maf-tool[\s\S]*?```/g, '').trim();
}

export function StreamErrorCard({
  error,
  lastAssistant,
  onDismiss,
  onRetrySame,
  onRetryModel,
}: Props) {
  const partialContent = lastAssistant ? extractContent(lastAssistant) : '';
  const copyPartial = async () => {
    if (!partialContent) return;
    try {
      await navigator.clipboard.writeText(partialContent);
    } catch {
      /* 剪贴板不可用则静默失败 */
    }
  };

  return (
    <div
      className="chat-notice is-error"
      role="alert"
      style={{ display: 'flex', flexDirection: 'column', gap: 8, padding: 12 }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
        <span className="chat-notice-text" style={{ flex: 1 }}>
          生成失败:{error}
        </span>
        <button type="button" className="btn ghost micro" onClick={onDismiss} title="关闭提示">
          ×
        </button>
      </div>
      <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
        <button type="button" className="btn primary micro" onClick={onRetrySame}>
          重试此轮
        </button>
        <button type="button" className="btn ghost micro" onClick={onRetryModel}>
          换模型重试
        </button>
        <button
          type="button"
          className="btn ghost micro"
          onClick={() => void copyPartial()}
          disabled={!partialContent}
          title={partialContent ? '把已生成的正文(不含工具块)复制到剪贴板' : '当前没有可复制的正文'}
        >
          复制已生成内容
        </button>
      </div>
    </div>
  );
}
