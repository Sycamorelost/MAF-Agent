import { useEffect, useMemo, useRef, useState } from 'react';
import { useAgentsStore } from '../../stores/agents';
import { useProvidersStore } from '../../stores/providers';
import * as ipc from '../../lib/ipc';
import { emptyEditor, toLines, CAT_LABEL, CAT_ORDER, type EditorState } from '../../components/agent/AgentCard';
import { AgentGrid, type AgentGroup } from './AgentGrid';
import { AgentEditorDialog } from './AgentEditorDialog';
import { AgentVariantDialog, type VariantDraft } from './AgentVariantDialog';
import { uiConfirm } from '../../components/confirmService';

/** 设置页 → 智能体管理:列表 / 新建 / 编辑 / 删除 / 创建变体。 */
export function AgentsView() {
  const { templates, loaded, load, save, remove, restoreBuiltins } = useAgentsStore();
  const { templates: providers } = useProvidersStore();

  const [query, setQuery] = useState('');
  const [editor, setEditor] = useState<EditorState | null>(null);
  const [saving, setSaving] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  /** 简单/高级模式(默认简单;编辑已存在智能体时跟随其复杂度)。 */
  const [advanced, setAdvanced] = useState(false);
  const fileInputRef = useRef<HTMLInputElement>(null);
  const [variant, setVariant] = useState<VariantDraft | null>(null);

  useEffect(() => {
    if (!loaded) void load();
  }, [loaded, load]);

  /** 可用模型列表(所有服务商已配置的模型并集)。 */
  const availableModels = useMemo(() => {
    const set = new Set<string>();
    for (const p of providers) for (const m of p.models) set.add(m);
    return Array.from(set);
  }, [providers]);

  const groups = useMemo<AgentGroup[]>(() => {
    const q = query.trim().toLowerCase();
    const list = q
      ? templates.filter(
          (t) =>
            t.name.toLowerCase().includes(q) ||
            t.description.toLowerCase().includes(q) ||
            t.category.toLowerCase().includes(q),
        )
      : templates;
    const map = new Map<string, ipc.AgentTemplate[]>();
    for (const t of list) {
      const arr = map.get(t.category) ?? [];
      arr.push(t);
      map.set(t.category, arr);
    }
    return CAT_ORDER.map((k) => ({ cat: k, label: CAT_LABEL[k] ?? k, items: map.get(k) ?? [] })).filter(
      (g) => g.items.length > 0,
    );
  }, [templates, query]);

  const openNew = () => {
    setVariant(null);
    setAdvanced(false);
    setEditor(emptyEditor());
  };

  const openEdit = (t: ipc.AgentTemplate) => {
    setVariant(null);
    // 若模板含 v2 高级字段(开场白/建议/工具策略等非空),默认进入高级模式
    const hasAdvanced =
      (t.opening_message ?? '').length > 0 ||
      (t.suggestions ?? []).length > 0 ||
      t.tool_policy != null ||
      (t.thinking_level ?? '').length > 0 ||
      t.temperature != null ||
      (t.doc_pipeline ?? '').length > 0 ||
      (t.triggers ?? []).length > 0;
    setAdvanced(hasAdvanced);
    setEditor({
      mode: 'edit',
      agent_id: t.agent_id,
      name: t.name,
      icon: t.icon,
      description: t.description,
      category: t.category,
      recommended_model: t.recommended_model,
      memory_strategy: t.memory_strategy,
      system_prompt: t.system_prompt,
      input_hints: (t.input_hints ?? []).join('\n'),
      memory_write: t.memory_write,
      memory_sections: (t.memory_sections ?? []).join('\n'),
      base_agent: t.base_agent ?? null,
      storage: t.storage === 'decoupled' ? 'decoupled' : 'coupled',
      prompt_file: t.prompt_file ?? '',
      tools_file: t.tools_file ?? '',
    });
  };

  const openVariant = (t: ipc.AgentTemplate) => {
    setEditor(null);
    setVariant({
      baseId: t.agent_id,
      name: '',
      model: t.recommended_model,
      strategy: t.memory_strategy,
      suffix: '',
    });
  };

  const onSubmitEditor = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!editor || saving) return;
    const name = editor.name.trim();
    const prompt = editor.system_prompt.trim();
    if (!name || !prompt) {
      setMsg('名称与 system_prompt 不能为空');
      return;
    }
    // H3:decoupled 模式 prompt_file/tools_file 必须落在 agents_prompts/ 或 skills/ 白名单目录
    if (editor.storage === 'decoupled') {
      const fileOk = (p: string) => {
        if (!p) return true;
        // 允许相对路径(agents_prompts/xxx.md)或绝对路径(.../agents_prompts/xxx.md)
        // 但必须包含 agents_prompts/ 或 skills/ 目录段
        const normalized = p.replace(/\\/g, '/');
        return /(^|\/)(agents_prompts|skills)\//.test(normalized) && /\.(md|json)$/.test(normalized);
      };
      if (editor.prompt_file && !fileOk(editor.prompt_file)) {
        setMsg('prompt_file 必须位于 agents_prompts/ 或 skills/ 目录下(.md)');
        return;
      }
      if (editor.tools_file && !fileOk(editor.tools_file)) {
        setMsg('tools_file 必须位于 agents_prompts/ 或 skills/ 目录下(.json)');
        return;
      }
    }
    setSaving(true);
    try {
      const agent_id =
        editor.mode === 'edit'
          ? editor.agent_id
          : `custom--${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
      await save({
        agent_id,
        name,
        icon: editor.icon,
        description: editor.description.trim(),
        category: editor.category,
        recommended_model: editor.recommended_model.trim(),
        memory_strategy: editor.memory_strategy,
        system_prompt: prompt,
        input_hints: toLines(editor.input_hints),
        memory_write: editor.memory_strategy === 'none' ? false : editor.memory_write,
        memory_sections: toLines(editor.memory_sections),
        base_agent: editor.base_agent,
        builtin: false,
        storage: editor.storage,
        prompt_file: editor.storage === 'decoupled' ? editor.prompt_file || null : null,
        tools_file: editor.storage === 'decoupled' ? editor.tools_file || null : null,
      });
      setEditor(null);
      setMsg(editor.mode === 'edit' ? '已保存修改' : '已创建智能体');
      window.setTimeout(() => setMsg(null), 2200);
    } catch (err) {
      setMsg(`保存失败:${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setSaving(false);
    }
  };

  const onCreateVariant = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!variant) return;
    const base = templates.find((t) => t.agent_id === variant.baseId);
    if (!base) return;
    setSaving(true);
    try {
      const id = `${base.agent_id}--${Date.now().toString(36)}`;
      const name = variant.name.trim() || `${base.name}(变体)`;
      const system_prompt = `${base.system_prompt}${variant.suffix.trim() ? `\n\n${variant.suffix.trim()}` : ''}`;
      await save({
        agent_id: id,
        name,
        icon: base.icon,
        description: base.description,
        category: base.category,
        recommended_model: variant.model.trim() || base.recommended_model,
        memory_strategy: variant.strategy,
        system_prompt,
        input_hints: base.input_hints,
        memory_write: base.memory_write,
        memory_sections: base.memory_sections,
        base_agent: base.agent_id,
        builtin: false,
      });
      setVariant(null);
      setMsg('已创建变体');
      window.setTimeout(() => setMsg(null), 2200);
    } catch (err) {
      setMsg(`保存失败:${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setSaving(false);
    }
  };

  const onExport = async (t: ipc.AgentTemplate) => {
    try {
      const path = await ipc.exportAgentToFile(t.agent_id);
      if (path) {
        setMsg(`已导出「${t.name}」到:${path}`);
        window.setTimeout(() => setMsg(null), 2600);
      }
      // 用户取消(path 为 null)不提示
    } catch (err) {
      setMsg(`导出失败:${err instanceof Error ? err.message : String(err)}`);
      window.setTimeout(() => setMsg(null), 2600);
    }
  };

  return (
    <div className="set-block">
      <div className="set-head">智能体管理</div>
      <p className="set-desc">
        管理全部智能体(内置 + 自定义)。除「默认助手」外均可直接删除,删除的内置可通过「恢复内置」找回;
        新建可选简单模式(核心字段)或高级模式(完整配置)。
      </p>

      {msg && (
        <div className="set-msg">
          {msg}
        </div>
      )}

      <div className="set-row set-toolbar">
        <input
          className="pg-field"
          placeholder="搜索名称或描述…"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          style={{ flex: 1, minWidth: 0 }}
        />
        <button type="button" className="btn-primary" onClick={openNew}>
          新建智能体
        </button>
        <button
          type="button"
          className="btn-ghost"
          onClick={() => fileInputRef.current?.click()}
        >
          导入
        </button>
        <button
          type="button"
          className="btn-ghost"
          onClick={async () => {
            if (
              await uiConfirm({
                title: '恢复内置',
                message: '恢复所有被删除的内置智能体?自定义与变体不受影响。',
                confirmText: '恢复',
              })
            )
              await restoreBuiltins();
          }}
        >
          恢复内置
        </button>
        <input
          ref={fileInputRef}
          type="file"
          accept="application/json,.json"
          style={{ display: 'none' }}
          onChange={async (e) => {
            const f = e.target.files?.[0];
            e.target.value = '';
            if (!f) return;
            try {
              const text = await f.text();
              await ipc.importAgentTemplate(text);
              setMsg('导入成功');
              window.setTimeout(() => setMsg(null), 2000);
              await load();
            } catch (err) {
              setMsg(`导入失败:${err instanceof Error ? err.message : String(err)}`);
            }
          }}
        />
      </div>

      <AgentGrid
        groups={groups}
        onExport={onExport}
        onEdit={openEdit}
        onCreateVariant={openVariant}
        onRemove={(t) => remove(t.agent_id)}
      />

      {/* 编辑器 */}
      {editor && (
        <AgentEditorDialog
          editor={editor}
          saving={saving}
          advanced={advanced}
          availableModels={availableModels}
          onToggleAdvanced={setAdvanced}
          onChange={setEditor}
          onClose={() => setEditor(null)}
          onSubmit={onSubmitEditor}
        />
      )}

      {/* 变体创建表单 */}
      {variant && (
        <AgentVariantDialog
          variant={variant}
          availableModels={availableModels}
          saving={saving}
          onChange={setVariant}
          onClose={() => setVariant(null)}
          onSubmit={onCreateVariant}
        />
      )}
    </div>
  );
}
