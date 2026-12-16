import type { AgentTemplate } from '../../lib/ipc';

interface ChatEmptyStateProps {
  agent: AgentTemplate | null;
  /** 点击建议 chip 时填入输入框 */
  onPickSuggestion: (text: string) => void;
}

/** 默认空会话的 4 条示例 prompt(参考 Obsidian 新建标签页的中央 pill 队列)。 */
const DEFAULT_PROMPTS = [
  '帮我写一封正式的工作汇报邮件',
  '用三步法拆解这个问题并给方案',
  '把这段文字改写成更简洁的版本',
  '帮我整理今天的待办清单',
];

/** 空会话占位:智能体开场白 + 追问建议 / 默认中央 pill 队列。 */
export function ChatEmptyState({ agent, onPickSuggestion }: ChatEmptyStateProps) {
  const opening = agent?.opening_message?.trim();
  const hasAgentContent = !!opening || !!agent?.suggestions?.length;

  // 智能体绑定分支:保持原有行为
  if (hasAgentContent) {
    return (
      <div className="main-empty">
        {opening ? <div>{opening}</div> : null}
        {!!agent?.suggestions?.length && (
          <div className="main-empty-sugs">
            {agent.suggestions!.map((s) => (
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

  // 默认空会话(未绑定智能体):Obsidian 风格中央竖向 pill 队列
  return (
    <div className="main-empty">
      <div className="main-empty-title">今天想做点什么?</div>
      <div className="main-empty-sugs">
        {DEFAULT_PROMPTS.map((p) => (
          <button
            key={p}
            type="button"
            className="main-empty-sug"
            onClick={() => onPickSuggestion(p)}
          >
            {p}
          </button>
        ))}
      </div>
    </div>
  );
}
