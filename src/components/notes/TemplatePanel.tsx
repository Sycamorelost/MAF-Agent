import { useCallback, useEffect, useState } from 'react';
import * as ipc from '../../lib/ipc';
import { uiConfirm } from '../confirmService';
import { IconEdit, IconPlus, IconTrash, IconX } from '../icons';

/** 模板面板:本地模板列表、从模板新建、模板编辑、周期笔记设置。 */

export interface TemplatePanelProps {
  /** 笔记编辑器里选中的文本,填入 {{selection}} */
  selection?: string;
  onClose: () => void;
  onCreated: (doc: ipc.NoteDoc) => void;
}

interface Draft {
  id: string;
  name: string;
  description: string;
  tags: string;
  body: string;
}

function errText(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

const VAR_HINT =
  '{{date}} 日期 · {{date:YYYY-MM-DD}} 自定义日期 · {{week}} 周 · {{time}} 时间 · ' +
  '{{project}} 项目名 · {{selection}} 选中文本 · {{title}} 标题';

export function TemplatePanel({ selection, onClose, onCreated }: TemplatePanelProps) {
  const [templates, setTemplates] = useState<ipc.NoteTemplate[]>([]);
  const [config, setConfig] = useState<ipc.NoteTemplateConfig | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      const overview = await ipc.noteTemplateList();
      setTemplates(overview.templates);
      setConfig(overview.config);
    } catch (e) {
      setError(errText(e));
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const createNote = async (template: ipc.NoteTemplate) => {
    setBusy(true);
    setError(null);
    try {
      const picked = selection?.trim() ? selection : null;
      const doc = await ipc.noteTemplateCreate(template.id, null, picked);
      onCreated(doc);
      onClose();
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(false);
    }
  };

  const startEdit = (template?: ipc.NoteTemplate) => {
    setMessage(null);
    setDraft(
      template
        ? {
            id: template.id,
            name: template.name,
            description: template.description,
            tags: template.tags.join(', '),
            body: template.body,
          }
        : { id: '', name: '', description: '', tags: '', body: '' },
    );
  };

  const saveDraft = async () => {
    if (!draft) return;
    setBusy(true);
    setError(null);
    setMessage(null);
    try {
      const saved = await ipc.noteTemplateSave({
        id: draft.id,
        name: draft.name,
        description: draft.description,
        tags: draft.tags
          .split(/[,，]/)
          .map((s) => s.trim())
          .filter(Boolean),
        body: draft.body,
      });
      setDraft(null);
      setMessage(`已保存模板「${saved.name}」`);
      await refresh();
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(false);
    }
  };

  const remove = async (template: ipc.NoteTemplate) => {
    const ok = await uiConfirm({
      title: '删除模板',
      message: `删除模板「${template.name}」?已生成的笔记不受影响。`,
      danger: true,
      confirmText: '删除',
    });
    if (!ok) return;
    setBusy(true);
    setError(null);
    setMessage(null);
    try {
      await ipc.noteTemplateDelete(template.id);
      setMessage('已删除模板,历史笔记保留');
      await refresh();
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(false);
    }
  };

  const patchConfig = (patch: Partial<ipc.NoteTemplateConfig>) =>
    setConfig((c) => (c ? { ...c, ...patch } : c));

  const saveConfig = async () => {
    if (!config) return;
    setBusy(true);
    setError(null);
    setMessage(null);
    try {
      setConfig(await ipc.noteTemplateConfigSave(config));
      setMessage('已保存周期设置');
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className="att-modal-mask"
      role="presentation"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="att-modal tpl-modal" role="dialog" aria-modal="true" aria-label="模板">
        <div className="att-modal-head">
          <span className="t">模板</span>
          <span className="att-modal-sub">变量在新建笔记时替换;周期生成默认关闭</span>
          <button onClick={onClose} title="关闭">
            <IconX size={14} />
          </button>
        </div>
        <div className="att-modal-body tpl-body">
          {error && (
            <div className="dwb-err" role="alert">
              {error}
            </div>
          )}
          {message && <div className="set-hint">{message}</div>}

          {draft ? (
            <div className="tpl-editor">
              <div className="tpl-vars">{VAR_HINT}</div>
              <div className="tpl-field">
                <span className="lbl">名称</span>
                <input
                  value={draft.name}
                  placeholder="如:周报"
                  spellCheck={false}
                  onChange={(e) => setDraft({ ...draft, name: e.target.value })}
                />
              </div>
              <div className="tpl-field">
                <span className="lbl">描述</span>
                <input
                  value={draft.description}
                  placeholder="一句话说明用途"
                  spellCheck={false}
                  onChange={(e) => setDraft({ ...draft, description: e.target.value })}
                />
              </div>
              <div className="tpl-field">
                <span className="lbl">标签</span>
                <input
                  value={draft.tags}
                  placeholder="逗号分隔"
                  spellCheck={false}
                  onChange={(e) => setDraft({ ...draft, tags: e.target.value })}
                />
              </div>
              <textarea
                className="tpl-body-input"
                rows={12}
                value={draft.body}
                placeholder={'# {{date}}\n\n## 待办\n\n- [ ] '}
                spellCheck={false}
                onChange={(e) => setDraft({ ...draft, body: e.target.value })}
              />
              <div className="tpl-editor-foot">
                <button
                  className="btn xs primary"
                  disabled={busy || !draft.name.trim()}
                  onClick={() => void saveDraft()}
                >
                  保存模板
                </button>
                <button className="btn xs" disabled={busy} onClick={() => setDraft(null)}>
                  取消
                </button>
              </div>
            </div>
          ) : (
            <>
              <div className="tpl-toolbar">
                <button className="btn xs" disabled={busy} onClick={() => startEdit()}>
                  <IconPlus size={12} /> 新建模板
                </button>
                <span className="tpl-vars">{VAR_HINT}</span>
              </div>
              {selection?.trim() ? (
                <div className="tpl-hint">新建笔记时会把编辑器选中文本填入 {'{{selection}}'}</div>
              ) : null}

              <ul className="tpl-list">
                {templates.length === 0 && <li className="tpl-empty">还没有模板,先新建一个。</li>}
                {templates.map((t) => (
                  <li key={t.id}>
                    <div className="tpl-main">
                      <div className="tpl-name">
                        {t.name}
                        {t.builtin && <span className="tpl-badge">内置</span>}
                      </div>
                      {t.description && <div className="tpl-desc">{t.description}</div>}
                      {t.tags.length > 0 && <div className="tpl-tags">{t.tags.join(' · ')}</div>}
                    </div>
                    <div className="tpl-acts">
                      <button className="btn xs primary" disabled={busy} onClick={() => void createNote(t)}>
                        新建笔记
                      </button>
                      <button
                        className="btn xs"
                        disabled={busy}
                        title="编辑模板"
                        onClick={() => startEdit(t)}
                      >
                        <IconEdit size={12} />
                      </button>
                      <button
                        className="icon-btn danger"
                        disabled={busy}
                        title="删除模板"
                        onClick={() => void remove(t)}
                      >
                        <IconTrash size={12} />
                      </button>
                    </div>
                  </li>
                ))}
              </ul>

              {config && (
                <div className="tpl-period">
                  <div className="tpl-period-title">周期笔记</div>
                  <label className="tpl-row">
                    <input
                      type="checkbox"
                      checked={config.daily_enabled}
                      onChange={(e) => patchConfig({ daily_enabled: e.target.checked })}
                    />
                    <span>每日</span>
                    <select
                      value={config.daily_template}
                      onChange={(e) => patchConfig({ daily_template: e.target.value })}
                    >
                      {templates.map((t) => (
                        <option key={t.id} value={t.id}>
                          {t.name}
                        </option>
                      ))}
                    </select>
                    <input
                      className="tpl-input"
                      value={config.daily_title}
                      placeholder="标题,如 日记 {{date}}"
                      spellCheck={false}
                      onChange={(e) => patchConfig({ daily_title: e.target.value })}
                    />
                  </label>
                  <label className="tpl-row">
                    <input
                      type="checkbox"
                      checked={config.weekly_enabled}
                      onChange={(e) => patchConfig({ weekly_enabled: e.target.checked })}
                    />
                    <span>每周</span>
                    <select
                      value={config.weekly_template}
                      onChange={(e) => patchConfig({ weekly_template: e.target.value })}
                    >
                      {templates.map((t) => (
                        <option key={t.id} value={t.id}>
                          {t.name}
                        </option>
                      ))}
                    </select>
                    <input
                      className="tpl-input"
                      value={config.weekly_title}
                      placeholder="标题,如 周记 {{week}}"
                      spellCheck={false}
                      onChange={(e) => patchConfig({ weekly_title: e.target.value })}
                    />
                  </label>
                  <div className="tpl-period-foot">
                    <span className="tpl-hint">同名笔记已存在时不覆盖;删除模板不影响历史笔记。</span>
                    <button className="btn xs primary" disabled={busy} onClick={() => void saveConfig()}>
                      保存周期设置
                    </button>
                  </div>
                </div>
              )}
            </>
          )}
        </div>
      </div>
    </div>
  );
}
