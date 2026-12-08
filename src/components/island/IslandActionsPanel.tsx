/** 待你处理:把对话里需要人操作的事搬到状态岛上完成。
 *
 * - 待决策:单题且有选项 → 点选项即提交,或交给模型决定;多题 → 直接打开会话;
 * - 待审批:MCP 工具调用一键允许 / 拒绝;
 * - 进行中 / 待处理任务:点整行跳回所属会话。
 */
import { decisionSubmit } from '../../lib/ipc/decision';
import { mcpResolveApproval } from '../../lib/ipc/mcp';
import { islandOpenSession, type ActionDecision, type IslandActions } from '../../lib/ipc/island';
import { BellIcon, ChatIcon } from './IslandGlyphs';

interface Props {
  actions: IslandActions;
  /** 任一操作完成后回调父组件刷新。 */
  onChanged: () => void;
}

/** 单题且带选项的决策可直接在岛上点选。 */
function quickOptions(d: ActionDecision) {
  const q = d.questions[0];
  if (d.questions.length !== 1 || !q || !q.options.length) return [];
  return q.options.slice(0, 4);
}

export default function IslandActionsPanel({ actions, onChanged }: Props) {
  const { decisions, approvals, tasks } = actions;
  const empty = !decisions.length && !approvals.length && !tasks.length;

  const submit = (d: ActionDecision, optionId: string) => {
    const q = d.questions[0];
    if (!q) return;
    void decisionSubmit(
      d.decision_id,
      [{ question_id: q.id, selected: [optionId], custom: '' }],
      '',
      d.session_id,
    )
      .catch(() => {})
      .finally(onChanged);
  };

  const resolve = (approvalId: string, allow: boolean) => {
    void mcpResolveApproval(approvalId, { decision: allow ? 'allow' : 'deny' })
      .catch(() => {})
      .finally(onChanged);
  };

  const jump = (sessionId: string) => {
    void islandOpenSession(sessionId).catch(() => {});
  };

  if (empty) {
    return (
      <ul className="island-grid is-empty-only">
        <li className="island-empty">
          <BellIcon />
        </li>
      </ul>
    );
  }

  return (
    <div className="island-actions">
      {decisions.map((d) => {
        const opts = quickOptions(d);
        return (
          <div className="island-card" key={d.decision_id}>
            <div className="island-card-top">
              <span className="island-tag is-decision">待决策</span>
              <span className="island-card-title" title={d.topic}>
                {d.topic || d.questions[0]?.prompt || '需求决策'}
              </span>
              <button className="island-ico-btn" title="打开会话" onClick={() => jump(d.session_id)}>
                <ChatIcon />
              </button>
            </div>
            {opts.length > 0 && (
              <div className="island-chips">
                {opts.map((o) => (
                  <button
                    key={o.id}
                    className="island-chip"
                    title={o.description ?? o.title}
                    onClick={() => submit(d, o.id)}
                  >
                    {o.title}
                  </button>
                ))}
              </div>
            )}
          </div>
        );
      })}

      {approvals.map((a) => (
        <div className="island-card" key={a.approval_id}>
          <div className="island-card-top">
            <span className={`island-tag is-approval is-${a.risk}`}>待审批</span>
            <span className="island-card-title" title={`${a.server_name} · ${a.reason}`}>
              {a.tool_name}
            </span>
          </div>
          <div className="island-chips">
            <button className="island-chip is-ok" onClick={() => resolve(a.approval_id, true)}>
              允许
            </button>
            <button className="island-chip is-deny" onClick={() => resolve(a.approval_id, false)}>
              拒绝
            </button>
          </div>
        </div>
      ))}

      {tasks.map((t) => (
        <button
          type="button"
          className="island-card is-clickable"
          key={t.id}
          title="跳回会话"
          onClick={() => jump(t.session_id)}
        >
          <div className="island-card-top">
            <span className="island-tag is-task">{t.status === 'running' ? '进行中' : '待处理'}</span>
            <span className="island-card-title">{t.title}</span>
            <ChatIcon />
          </div>
        </button>
      ))}
    </div>
  );
}
