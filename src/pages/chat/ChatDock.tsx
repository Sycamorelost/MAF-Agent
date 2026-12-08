//! 会话状态坞:底部固定区同一时刻只出现一张主卡。
//!
//! 优先级:待决策卡 > 待办 > 一行状态。
//! - 有待决策时,待办压成一行灰字(不出现第二条描边卡片);
//! - 决策摘要下沉到消息流(`DecisionSummaryRow`),自动决策提示在 Composer 下方一行。

import { ChatTodos } from './ChatTodos';
import { DecisionPrompt } from './DecisionPrompt';
import type { DecisionState } from './useDecisionState';

interface Props {
  sessionId: string;
  decision: DecisionState;
  /** 原 run 已中断时的续跑入口(带回决策所属会话)。 */
  onResume: (text: string, ownerSessionId: string) => void;
  onNotice: (msg: string) => void;
}

export function ChatDock({ sessionId, decision, onResume, onNotice }: Props) {
  const hasDecision = decision.pending.length > 0;
  return (
    <div className="chat-dock">
      {/* key 会话:切会话立即重置草稿/关闭态,不留上一会话的卡片残影 */}
      {hasDecision && <DecisionPrompt key={sessionId} state={decision} onResume={onResume} />}
      <ChatTodos sessionId={sessionId} onNotice={onNotice} compact={hasDecision} />
    </div>
  );
}
