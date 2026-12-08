import { useEffect, useState } from 'react';
import * as ipc from '../../lib/ipc';
import type { MemorySettings } from '../../lib/ipc';
import { IconCheck } from '../../components/icons';

/** 设置 · 记忆策略:自动记忆、候选确认、三层预算、MCP 写入策略。 */
export function MemorySettingsCard() {
  const [s, setS] = useState<MemorySettings | null>(null);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void ipc.memorySettingsGet().then(setS).catch((e) => setError(String(e)));
  }, []);

  if (!s) {
    return (
      <div className="set-card">
        <div className="set-card-h">记忆策略</div>
        <div className="set-card-b set-desc">{error ?? '加载中…'}</div>
      </div>
    );
  }

  const patch = (p: Partial<MemorySettings>) => {
    setS({ ...s, ...p });
    setSaved(false);
  };

  const save = async () => {
    try {
      await ipc.memorySettingsSave(s);
      setSaved(true);
      setTimeout(() => setSaved(false), 1500);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <div className="set-card">
      <div className="set-card-h">
        记忆策略
        {saved && (
          <span className="st"><IconCheck size={13} />已保存</span>
        )}
      </div>
      <div className="set-card-b">
        <label className="set-row">
          <span className="lbl">自动记忆</span>
          <input
            type="checkbox"
            checked={s.auto_memory}
            onChange={(e) => patch({ auto_memory: e.target.checked })}
          />
          <span className="set-hint">关闭后不再自动提炼条目(手动与 MCP 仍可用;与 Agent memory_write 取 AND)</span>
        </label>
        <label className="set-row">
          <span className="lbl">会话直接生效</span>
          <input
            type="checkbox"
            checked={s.direct_session}
            onChange={(e) => patch({ direct_session: e.target.checked })}
          />
          <span className="set-hint">关闭后会话内自动记忆也进候选收件箱</span>
        </label>
        <label className="set-row">
          <span className="lbl">项目候选确认</span>
          <input
            type="checkbox"
            checked={s.project_candidate}
            onChange={(e) => patch({ project_candidate: e.target.checked })}
          />
          <span className="set-hint">项目内跨会话共享记忆需确认后生效</span>
        </label>
        <label className="set-row">
          <span className="lbl">全局候选确认</span>
          <input
            type="checkbox"
            checked={s.global_candidate}
            onChange={(e) => patch({ global_candidate: e.target.checked })}
          />
        </label>
        <div className="set-row">
          <span className="lbl">MCP 写入</span>
          <select
            className="pg-field"
            value={s.mcp_write}
            onChange={(e) => patch({ mcp_write: e.target.value as MemorySettings['mcp_write'] })}
          >
            <option value="candidate">写入候选(推荐)</option>
            <option value="direct">直接生效</option>
            <option value="readonly">只读(拒绝写入)</option>
          </select>
        </div>
        <div className="set-row">
          <span className="lbl">预算 tokens</span>
          <input
            className="pg-field"
            type="number"
            min={100}
            max={8000}
            value={s.budget_global}
            onChange={(e) => patch({ budget_global: Number(e.target.value) || 300 })}
            title="全局"
          />
          <input
            className="pg-field"
            type="number"
            min={100}
            max={8000}
            value={s.budget_project}
            onChange={(e) => patch({ budget_project: Number(e.target.value) || 800 })}
            title="项目"
          />
          <input
            className="pg-field"
            type="number"
            min={100}
            max={8000}
            value={s.budget_session}
            onChange={(e) => patch({ budget_session: Number(e.target.value) || 1500 })}
            title="会话"
          />
          <span className="set-hint">依次为 全局 / 项目 / 会话</span>
        </div>
        {error && <div className="set-hint" style={{ color: 'var(--err)' }}>{error}</div>}
        <div className="set-actions" style={{ marginTop: 'var(--space-3)' }}>
          <span className="sp" />
          <button className="btn-primary" onClick={() => void save()}>保存记忆策略</button>
        </div>
      </div>
    </div>
  );
}
