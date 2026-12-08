import { IconX } from '../../components/icons';
import type { SwitchBanner } from './useModelHandoff';

interface ChatBannersProps {
  /** D3.2:模型切换横幅(含注入内容入口) */
  switchBanner: SwitchBanner | null;
  /** D3.5:上下文压缩提示 */
  compressNotice: string | null;
  onShowInjected: () => void;
  onCloseSwitch: () => void;
  onCloseCompress: () => void;
}

/**
 * 会话页顶部提示:切换、压缩、错误共用同一 notice 外观(一行 + 可关闭)。
 * 同一时刻最多一条,避免顶部堆叠条带;切换提示优先。
 */
export function ChatBanners({
  switchBanner,
  compressNotice,
  onShowInjected,
  onCloseSwitch,
  onCloseCompress,
}: ChatBannersProps) {
  if (switchBanner) {
    return (
      <div className="chat-notice">
        <span className="chat-notice-text">
          已从 {switchBanner.from} 切换到 {switchBanner.to} · 记忆已注入约{' '}
          {switchBanner.tokens} tokens
        </span>
        <button type="button" className="chat-notice-btn" onClick={onShowInjected}>
          查看注入内容
        </button>
        <button type="button" className="chat-notice-close" title="关闭" onClick={onCloseSwitch}>
          <IconX size={14} />
        </button>
      </div>
    );
  }
  if (compressNotice) {
    return (
      <div className="chat-notice is-warn">
        <span className="chat-notice-text">{compressNotice}</span>
        <button type="button" className="chat-notice-close" title="关闭" onClick={onCloseCompress}>
          <IconX size={14} />
        </button>
      </div>
    );
  }
  return null;
}
