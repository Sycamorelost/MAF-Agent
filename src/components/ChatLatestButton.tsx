import { IconArrowDown } from './icons';

export function ChatLatestButton({ hasActivity, onClick }: { hasActivity: boolean; onClick: () => void }) {
  return (
    <button
      type="button"
      className="chat-latest"
      aria-label="回到最新进度"
      title="回到最新进度"
      onClick={onClick}
    >
      <IconArrowDown size={18} />
      {hasActivity && <span className="chat-latest-dot" aria-hidden="true" />}
    </button>
  );
}
