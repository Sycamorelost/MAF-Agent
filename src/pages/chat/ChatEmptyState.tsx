import type { AgentTemplate } from '../../lib/ipc';

interface ChatEmptyStateProps {
  agent: AgentTemplate | null;
  /** 点击建议 chip 时填入输入框 */
  onPickSuggestion: (text: string) => void;
}

/** 空会话占位:智能体开场白 + 追问建议。 */
export function ChatEmptyState({ agent, onPickSuggestion }: ChatEmptyStateProps) {
  const opening = agent?.opening_message?.trim();
  // 无智能体开场白与建议时不渲染任何占位(气泡图标与空容器一并移除)
  if (!opening && !agent?.suggestions?.length) return null;
  return (
    <div className="main-empty">
      {opening ? <div>{opening}</div> : null}
      {!!agent?.suggestions?.length && (
        <div className="main-empty-sugs">
          {agent.suggestions.map((s) => (
            <button
              key={s}
              type="button"
              className="main-empty-sug"
              onClick={() => onPickSuggestion(s)}
            >
              {s}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
