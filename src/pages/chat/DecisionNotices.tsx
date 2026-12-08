//! 决策结果的两处轻量呈现:
//! - `DecisionSummaryRow`:已解决摘要,放在消息流末尾,不再占底部固定区;
//! - `DecisionAutoNote`:自动决策提示,Composer 下方一行,仅会话策略为 auto 时出现。

import { useState } from 'react';
import { summaryTitle } from './decisionModel';
import type { DecisionState } from './useDecisionState';

/** 已关闭的决策摘要:按 decision_id 记录,跨会话切换与重启后仍然隐藏。 */
const DISMISS_KEY = 'myagent.decision.dismissed.v1';
const DISMISS_LIMIT = 50;

function readDismissed(): string[] {
  if (typeof localStorage === 'undefined') return [];
  try {
    const list: unknown = JSON.parse(localStorage.getItem(DISMISS_KEY) ?? '[]');
    return Array.isArray(list) ? list.filter((v): v is string => typeof v === 'string') : [];
  } catch {
    return [];
  }
}

/** 记住本次关闭;存储不可用时退化为仅当前组件内隐藏。 */
function rememberDismissed(id: string): string[] {
  const next = [id, ...readDismissed().filter((v) => v !== id)].slice(0, DISMISS_LIMIT);
  if (typeof localStorage !== 'undefined') {
    try {
      localStorage.setItem(DISMISS_KEY, JSON.stringify(next));
    } catch {
      // 隐私模式或配额不足:忽略持久化失败,不影响本次关闭
    }
  }
  return next;
}

/** 已解决摘要:时间线末尾的轻量行(不描边、不抢输入区注意力)。 */
export function DecisionSummaryRow({ state }: { state: DecisionState }) {
  const latest = state.recent[0];
  const [dismissed, setDismissed] = useState<string[]>(readDismissed);
  // 只认最近一条:关掉最新摘要后不把更早的旧摘要顶上来。
  if (!latest || dismissed.includes(latest.decision_id)) return null;
  return (
    <section className="dec-summary-row" aria-label="需求决策结果">
      <div className="dec-summary-head">
        <span className="dec-kicker">{summaryTitle(latest)}</span>
        <span className="dec-summary-topic">{latest.topic}</span>
        <button
          type="button"
          className="dec-summary-close"
          aria-label="关闭决策摘要（不再显示）"
          title="关闭后不再显示"
          onClick={() => setDismissed(rememberDismissed(latest.decision_id))}
        >
          ×
        </button>
      </div>
      <p className="dec-summary-text">{latest.summary}</p>
    </section>
  );
}

/** 自动决策提示:一行 inline note,提供会话级「恢复询问」。 */
export function DecisionAutoNote({ state }: { state: DecisionState }) {
  if (!state.sessionAuto) return null;
  return (
    <div className="dec-inline-note">
      <span className="dec-inline-text">本会话自动决策:模型自行选择方案并说明假设。</span>
      <button type="button" className="dec-inline-btn" onClick={() => void state.restoreAsk()}>
        恢复询问
      </button>
      {state.error && (
        <span className="dec-error" role="alert">
          {state.error}
        </span>
      )}
    </div>
  );
}
