import * as ipc from '../../lib/ipc';
import { agentIconComponent } from '../icons';
import { uiConfirm } from '../confirmService';

interface CardProps {
  t: ipc.AgentTemplate;
  isActive: boolean;
  sessionId?: string | null;
  onSelect: (agentId: string) => void;
  onApplyPrompt: (agentId: string) => void;
  onCreateVariant: (t: ipc.AgentTemplate) => void;
  onEdit: (t: ipc.AgentTemplate) => void;
  onRemove: (agentId: string) => void;
  /** M5:该 agent_id 与某个 skill 同名 → 展示「与 Skill 冲突」警告徽章 */
  conflict?: boolean;
}

/** 智能体卡片:绑定 / 应用为提示词 / 创建变体 / 编辑 / 删除。 */
export function AgentCard({
  t,
  isActive,
  sessionId,
  onSelect,
  onApplyPrompt,
  onCreateVariant,
  onEdit,
  onRemove,
  conflict,
}: CardProps) {
  const Icon = agentIconComponent(t.icon);
  return (
    <div className={`agent-card ${isActive ? 'active' : ''}`} onClick={() => onSelect(t.agent_id)}>
      <div className="agent-card-head">
        <Icon size={18} />
        <div style={{ flex: 1, minWidth: 0 }}>
          <div className="agent-card-name">{t.name}</div>
          <div className="agent-card-desc">{t.description}</div>
        </div>
        {isActive && <span className="agent-card-badge" style={{ background: 'var(--ok)' }}>当前</span>}
        {t.base_agent && <span className="agent-card-badge">变体</span>}
        {conflict && (
          <span
            className="agent-card-badge"
            style={{ background: 'var(--warn, #b26a00)' }}
            title="该 id 同时存在于 skill 索引,实际只会被后加载者使用,建议改名"
          >
            与 Skill 冲突
          </span>
        )}
      </div>
      <div className="agent-card-meta">
        <span>模型 {t.recommended_model}</span>
        <span>·</span>
        <span>{t.memory_strategy === 'none' ? '不注入记忆' : `注入 ${t.memory_strategy}`}</span>
        {t.memory_write ? <span className="agent-card-ok">· 自动提炼</span> : <span>· 不提炼</span>}
      </div>
      <div className="agent-card-actions">
        {sessionId && (
          <button
            type="button"
            className="btn ghost micro"
            title="不绑定 Agent,仅把渲染后的提示词写入会话设置"
            onClick={(e) => {
              e.stopPropagation();
              void onApplyPrompt(t.agent_id);
            }}
          >
            应用为提示词
          </button>
        )}
        {t.builtin && (
          <button
            type="button"
            className="btn ghost micro"
            onClick={(e) => {
              e.stopPropagation();
              onCreateVariant(t);
            }}
          >
            创建变体
          </button>
        )}
        {!t.builtin && (
          <>
            <button
              type="button"
              className="btn ghost micro"
              onClick={(e) => {
                e.stopPropagation();
                onEdit(t);
              }}
            >
              编辑
            </button>
            <button
              type="button"
              className="btn ghost micro"
              onClick={(e) => {
                e.stopPropagation();
                void (async () => {
                  if (
                    await uiConfirm({
                      title: '删除模板',
                      message: `删除自定义模板「${t.name}」?`,
                      danger: true,
                      confirmText: '删除',
                    })
                  )
                    onRemove(t.agent_id);
                })();
              }}
            >
              删除
            </button>
          </>
        )}
      </div>
    </div>
  );
}
