import { useState } from 'react';
import * as ipc from '../../lib/ipc';
import { IconChevronDown, IconPlus, IconRefresh, IconTrash } from '../../components/icons';
import { uiConfirm } from '../../components/confirmService';
import { parseModelIds } from '../../lib/modelList';
import { ModelConfigCard } from './ModelConfigCard';
import { ProviderKeySlots } from './ProviderKeySlots';

export function ProviderSettingsCard({
  tpl,
  hasKey,
  keyInput,
  onKeyInput,
  onClearKey,
  savingKey,
  overrides,
  cards,
  onPatch,
  onFetch,
  fetching,
  fetchMsg,
  savingTpl,
  onEdit,
  onSetModels,
  onDelete,
  rotation,
  slots,
  onAddKey,
  onPatchSlot,
  onDeleteSlot,
  onPatchRotation,
  onSaveCard,
}: {
  tpl: ipc.ProviderTemplate;
  hasKey: boolean;
  keyInput: string;
  onKeyInput: (v: string) => void;
  onClearKey: () => void;
  savingKey: boolean;
  overrides: Record<string, ipc.ModelOverride>;
  cards: ipc.ModelCard[];
  onPatch: (model: string, patch: Partial<ipc.ModelOverride>) => void;
  onFetch: () => void;
  fetching: boolean;
  fetchMsg: string;
  savingTpl: boolean;
  onEdit: (patch: Partial<ipc.ProviderTemplate>) => void;
  /** 设置该服务商的模型列表(单个增删 / 批量导入 / 批量删除共用入口) */
  onSetModels: (ids: string[]) => void;
  onDelete: () => void;
  /** 该 Provider 的轮换配置(未配置时为 undefined) */
  rotation?: ipc.RotationConfig;
  /** 已配置的 Key 槽位 */
  slots: ipc.KeySlotView[];
  onAddKey: (label: string) => void;
  onPatchSlot: (
    slot: number,
    patch: { label?: string; enabled?: boolean; weight?: number; priority?: number },
  ) => void;
  onDeleteSlot: (slot: number) => void;
  onPatchRotation: (patch: {
    enabled?: boolean;
    cooldown_secs?: number;
    supports_stream_options?: boolean;
  }) => void;
  /** 模型卡价格/额度保存后,刷新卡片列表 */
  onSaveCard: () => void;
}) {
  const [open, setOpen] = useState(false);
  const [newModel, setNewModel] = useState('');
  const [newLabel, setNewLabel] = useState('');
  // 批量管理:勾选集合 + 批量导入草稿
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [importing, setImporting] = useState(false);
  const [importText, setImportText] = useState('');
  const models = tpl.all_models.length > 0 ? tpl.all_models : tpl.models;
  const rot = rotation ?? {
    enabled: false,
    strategy: 'round_robin',
    cooldown_secs: 60,
    supports_stream_options: true,
    keys: [],
  };

  /** 勾选集合中仍存在于当前列表的 id(列表刷新后自动忽略失效项) */
  const selectedInList = models.filter((m) => selected.has(m));

  /** 添加(输入框兼容粘贴多个 id:逗号/空格/换行分隔)。 */
  const addModel = () => {
    const ids = parseModelIds(newModel).filter((m) => !models.includes(m));
    if (ids.length > 0) onSetModels([...models, ...ids]);
    setNewModel('');
  };

  /** 删除单个模型(缓存中的价格/思考修正等元数据一并移除,故先确认)。 */
  const removeOne = async (m: string) => {
    if (
      !(await uiConfirm({
        title: '删除模型',
        message: `从「${tpl.display_name}」删除模型 ${m}?其价格 / 思考修正等元数据将一并移除。`,
        danger: true,
        confirmText: '删除',
      }))
    )
      return;
    onSetModels(models.filter((x) => x !== m));
    setSelected((s) => {
      if (!s.has(m)) return s;
      const next = new Set(s);
      next.delete(m);
      return next;
    });
  };

  /** 批量删除所选。 */
  const removeSelected = async () => {
    const n = selectedInList.length;
    if (n === 0) return;
    if (
      !(await uiConfirm({
        title: '批量删除模型',
        message: `从「${tpl.display_name}」删除所选 ${n} 个模型?其价格 / 思考修正等元数据将一并移除。`,
        danger: true,
        confirmText: '删除',
      }))
    )
      return;
    const del = new Set(selectedInList);
    onSetModels(models.filter((x) => !del.has(x)));
    setSelected(new Set());
  };

  /** 批量导入:解析文本,追加到现有列表末尾(自动去重)。 */
  const doImport = () => {
    const ids = parseModelIds(importText).filter((m) => !models.includes(m));
    if (ids.length > 0) onSetModels([...models, ...ids]);
    setImportText('');
    setImporting(false);
  };

  const toggleAll = (checked: boolean) => {
    setSelected(checked ? new Set(models) : new Set());
  };

  return (
    <div className={`prov-card${open ? ' open' : ''}`}>
      <div className="prov-card-h" onClick={() => setOpen((v) => !v)}>
        <IconChevronDown size={15} className="arr" />
        <span className="nm">{tpl.display_name}</span>
        <span className={`settings-badge ${hasKey ? 'ok' : ''}`}>
          {hasKey ? '已配置 Key' : '未配置'}
        </span>
        <span className="cnt">
          {tpl.models.length} / {models.length} 个模型
        </span>
        <span className="url">{tpl.base_url}</span>
        <button
          className="prov-del"
          title="删除该服务商(含内置模板)"
          disabled={savingTpl}
          onClick={(e) => {
            e.stopPropagation();
            onDelete();
          }}
        >
          <IconTrash size={14} />
        </button>
      </div>
      <div className="prov-card-b">
        {tpl.notice && <div className="prov-notice">{tpl.notice}</div>}
        <div className="set-row">
          <div className="set-fld">
            <label className="lbl">显示名</label>
            <input
              className="pg-field"
              defaultValue={tpl.display_name}
              spellCheck={false}
              disabled={savingTpl}
              onBlur={(e) => {
                const v = e.target.value.trim();
                if (v && v !== tpl.display_name) onEdit({ display_name: v });
                else e.target.value = tpl.display_name;
              }}
            />
          </div>
          <div className="set-fld">
            <label className="lbl">Base URL</label>
            <input
              className="pg-field"
              defaultValue={tpl.base_url}
              placeholder="https://api.example.com/v1"
              spellCheck={false}
              disabled={savingTpl}
              onBlur={(e) => {
                const v = e.target.value.trim();
                if (v !== tpl.base_url) onEdit({ base_url: v });
              }}
            />
          </div>
        </div>
        <div className="set-prov-line">
          <input
            className="pg-field"
            type="password"
            placeholder={hasKey ? '输入新 Key(追加为新槽位)' : '输入 API Key'}
            value={keyInput}
            onChange={(e) => onKeyInput(e.target.value)}
          />
          <input
            className="pg-field"
            style={{ maxWidth: 140 }}
            placeholder="备注(可选)"
            value={newLabel}
            spellCheck={false}
            onChange={(e) => setNewLabel(e.target.value)}
          />
          <button
            className="btn-primary"
            onClick={() => {
              onAddKey(newLabel);
              setNewLabel('');
            }}
            disabled={!keyInput || savingKey}
          >
            添加
          </button>
          {tpl.openai_compat && (
            <button className="btn-ghost" onClick={onFetch} disabled={!hasKey || fetching}>
              <IconRefresh size={13} />
              {fetching ? '拉取中…' : '从厂家拉取'}
            </button>
          )}
          {hasKey && (
            <button className="btn-ghost" onClick={onClearKey}>
              清除全部
            </button>
          )}
        </div>
        <ProviderKeySlots
          slots={slots}
          rot={rot}
          onPatchSlot={onPatchSlot}
          onDeleteSlot={onDeleteSlot}
          onPatchRotation={onPatchRotation}
        />
        {fetchMsg && (
          <div
            className="set-hint"
            style={{
              marginTop: 'var(--space-2)',
              color: fetchMsg.startsWith('拉取失败') ? 'var(--err)' : undefined,
            }}
          >
            {fetchMsg}
          </div>
        )}
        <div className="mcard-toolbar">
          {models.length > 0 && (
            <label className="mcard-selall">
              <input
                type="checkbox"
                checked={selectedInList.length > 0 && selectedInList.length === models.length}
                onChange={(e) => toggleAll(e.target.checked)}
              />
              全选
            </label>
          )}
          {selectedInList.length > 0 && (
            <span className="set-hint">已选 {selectedInList.length} 个</span>
          )}
          <span className="sp" />
          <button
            className="btn-ghost"
            disabled={selectedInList.length === 0 || savingTpl}
            onClick={() => void removeSelected()}
          >
            <IconTrash size={13} />
            删除所选
          </button>
          <button
            className="btn-ghost"
            disabled={savingTpl}
            onClick={() => setImporting((v) => !v)}
          >
            <IconPlus size={13} />
            批量导入
          </button>
        </div>
        {importing && (
          <div className="mcard-import">
            <textarea
              className="pg-field"
              rows={4}
              value={importText}
              spellCheck={false}
              placeholder={'粘贴模型 id 列表:每行一个,或用逗号 / 空格分隔\n如:\ndoubao-seedream-4-0-250828\ndoubao-seedance-1-0-pro-250528'}
              style={{ resize: 'vertical' }}
              onChange={(e) => setImportText(e.target.value)}
            />
            <div className="set-actions" style={{ marginTop: 'var(--space-2)' }}>
              <span className="set-hint">追加到现有列表末尾,自动去重</span>
              <span className="sp" />
              <button
                className="btn-ghost"
                onClick={() => {
                  setImporting(false);
                  setImportText('');
                }}
              >
                取消
              </button>
              <button
                className="btn-primary"
                disabled={!importText.trim() || savingTpl}
                onClick={doImport}
              >
                导入
              </button>
            </div>
          </div>
        )}
        {models.length > 0 ? (
          <div className="mcard-list">
            {models.map((m) => (
              <ModelConfigCard
                key={m}
                providerId={tpl.id}
                model={m}
                override={overrides[m]}
                card={cards.find((c) => c.provider === tpl.id && c.official_model_id === m)}
                onPatch={onPatch}
                onSaveCard={onSaveCard}
                selected={selected.has(m)}
                onSelect={(v) =>
                  setSelected((s) => {
                    const next = new Set(s);
                    if (v) next.add(m);
                    else next.delete(m);
                    return next;
                  })
                }
                onRemove={() => void removeOne(m)}
              />
            ))}
          </div>
        ) : (
          <div className="set-hint" style={{ marginTop: 'var(--space-3)' }}>
            暂无模型{hasKey ? ',可「从厂家拉取」获取' : ';配置 Key 后可「从厂家拉取」'}
            ,或用上方「批量导入」/ 下方输入框手动添加。
          </div>
        )}
        <div className="set-prov-line">
          <input
            className="pg-field"
            placeholder="手动添加模型 id,回车确认"
            value={newModel}
            spellCheck={false}
            disabled={savingTpl}
            onChange={(e) => setNewModel(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') addModel();
            }}
          />
          <button className="btn-ghost" onClick={addModel} disabled={!newModel.trim() || savingTpl}>
            <IconPlus size={13} />
            添加模型
          </button>
        </div>
      </div>
    </div>
  );
}

