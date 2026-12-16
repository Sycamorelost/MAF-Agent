//! 设置 · Skills 能力:展示当前生效层与被覆盖来源;
//! M2:同时展示解析失败的 SKILL.md,并提供「新建 Skill」入口;
//! M5:展示与 agent 同名 id 的冲突警告。

import { useEffect, useState } from 'react';
import * as ipc from '../../lib/ipc';

const SOURCE_LABEL: Record<string, string> = {
  builtin: '内置',
  global: '全局',
  project: '项目',
};

function sourceLabel(source: string): string {
  return SOURCE_LABEL[source] ?? source;
}

/** 纯展示组件:便于在没有 Tauri 环境时做渲染测试。 */
export function SkillsList({
  skills,
  conflictIds,
}: {
  skills: ipc.SkillInfo[];
  /** M5:与 agent 同名 id 的 skill id 集合(可选;不传则不展示冲突徽章) */
  conflictIds?: Set<string>;
}) {
  return (
    <div className="set-card">
      <div className="set-card-h">
        Skills 来源
        <span className="st">共 {skills.length} 项</span>
      </div>
      <div className="set-card-b">
        {skills.length === 0 ? (
          <p className="set-desc">当前工作区没有可用 Skills。</p>
        ) : (
          skills.map((skill) => {
            const conflicted = conflictIds?.has(skill.name) ?? false;
            return (
              <div key={`${skill.source}:${skill.name}`} className="set-row">
                <div className="lbl">
                  {skill.name}
                  <span className="st" style={{ marginLeft: 8 }}>
                    {sourceLabel(skill.source)}
                  </span>
                  {conflicted && (
                    <span
                      className="agent-card-badge"
                      style={{ marginLeft: 8, background: 'var(--warn, #b26a00)' }}
                      title={`该 id 同时存在于 agent 模板,会被静默覆盖`}
                    >
                      与 Agent 冲突
                    </span>
                  )}
                </div>
                <div>
                  <div>{skill.description}</div>
                  {skill.triggers.length > 0 && (
                    <div className="set-desc">触发:{skill.triggers.join('、')}</div>
                  )}
                  {skill.overrides.length > 0 && (
                    <div className="set-desc">
                      覆盖:{skill.overrides.map(sourceLabel).join('、')}
                    </div>
                  )}
                  {skill.path && <div className="set-desc">{skill.path}</div>}
                </div>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}

/** M2:新建 Skill 对话框(轻量表单,不引入独立组件文件)。 */
function NewSkillDialog({
  onClose,
  onCreated,
}: {
  onClose: () => void;
  onCreated: () => void;
}) {
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [triggers, setTriggers] = useState('');
  const [saving, setSaving] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = name.trim();
    if (!/^[A-Za-z0-9._-]+$/.test(trimmed) || trimmed.length > 80) {
      setErr('name 非法:仅允许字母/数字/点/下划线/连字符,长度 ≤80');
      return;
    }
    // M9 修复:拦截内置保留 id,避免与 agent 同名冲突
    const reserved = ['code-reviewer', 'general', 'explore', 'browser-use'];
    if (reserved.includes(trimmed.toLowerCase())) {
      setErr(`name 不能为内置保留 id(${reserved.join(', ')})`);
      return;
    }
    setSaving(true);
    setErr(null);
    try {
      const triggerList = triggers
        .split(',')
        .map((t) => t.trim())
        .filter(Boolean);
      await ipc.createSkill(trimmed, description.trim(), triggerList);
      onCreated();
      onClose();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="dialog-mask" onClick={onClose}>
      <div className="dialog" onClick={(e) => e.stopPropagation()} style={{ width: 420 }}>
        <div className="dialog-head">新建 Skill(全局)</div>
        <form onSubmit={submit} style={{ padding: 'var(--space-3)', display: 'flex', flexDirection: 'column', gap: 12 }}>
          <div>
            <label className="lbl">name(英文 id,目录名)</label>
            <input
              className="input"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="如 code-review-checklist"
              autoFocus
            />
          </div>
          <div>
            <label className="lbl">描述</label>
            <input
              className="input"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="一句话说明该 Skill 的用途"
            />
          </div>
          <div>
            <label className="lbl">触发词(逗号分隔,可选)</label>
            <input
              className="input"
              value={triggers}
              onChange={(e) => setTriggers(e.target.value)}
              placeholder="如 代码审查,review"
            />
          </div>
          {err && <div className="set-desc" style={{ color: 'var(--danger)' }}>{err}</div>}
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
            <button type="button" className="btn ghost" onClick={onClose} disabled={saving}>
              取消
            </button>
            <button type="submit" className="btn primary" disabled={saving}>
              {saving ? '创建中…' : '创建'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

/** 设置页入口:加载当前工作区 Skills;失败时只提示,不影响其他设置。 */
export function SkillsView() {
  const [result, setResult] = useState<ipc.SkillListResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [dialogOpen, setDialogOpen] = useState(false);

  const reload = () => {
    void ipc
      .listSkills()
      .then((items) => setResult(items))
      .catch((err: unknown) => setError(err instanceof Error ? err.message : String(err)));
  };

  useEffect(() => {
    reload();
  }, []);

  const conflictIds = new Set((result?.conflicts ?? []).map((c) => c.id));
  const parseErrors = result?.parse_errors ?? [];

  return (
    <>
      <h2>
        Skills 能力
        <button
          type="button"
          className="btn primary"
          style={{ float: 'right', marginTop: -4 }}
          onClick={() => setDialogOpen(true)}
        >
          新建 Skill
        </button>
      </h2>
      <p className="set-desc">
        这里只展示生效来源,不改变执行顺序:项目级同名覆盖全局,全局覆盖内置。
      </p>
      {error && <p className="set-desc">读取失败:{error}</p>}

      {parseErrors.length > 0 && (
        <div className="set-card">
          <div className="set-card-h">
            解析失败
            <span className="st">{parseErrors.length} 个</span>
          </div>
          <div className="set-card-b">
            <p className="set-desc">以下 SKILL.md 存在但未被加载,修复后保存即可生效:</p>
            {parseErrors.map((pe) => (
              <div key={pe.path} className="set-row">
                <div className="lbl" style={{ color: 'var(--danger)' }}>
                  {pe.path}
                  <span className="st" style={{ marginLeft: 8 }}>{sourceLabel(pe.source)}</span>
                </div>
                <div className="set-desc">{pe.reason}</div>
              </div>
            ))}
          </div>
        </div>
      )}

      <SkillsList skills={result?.skills ?? []} conflictIds={conflictIds} />

      {dialogOpen && (
        <NewSkillDialog onClose={() => setDialogOpen(false)} onCreated={reload} />
      )}
    </>
  );
}
