import { invoke } from '@tauri-apps/api/core';
import type { NoteDoc } from './notes';

// ============ W6 D-02 模板与周期笔记 ============

/** 本地模板(正文可含 {{date}} 等变量)。 */
export interface NoteTemplate {
  id: string;
  name: string;
  description: string;
  tags: string[];
  body: string;
  builtin: boolean;
  /** P1-2:`note`(默认) / `task`。 */
  kind: 'note' | 'task';
  created: string;
  updated: string;
}

/** 新建/编辑入参(id 为空 = 新建)。 */
export interface NoteTemplateInput {
  id: string;
  name: string;
  description: string;
  tags: string[];
  body: string;
  /** P1-2:`note`(默认) / `task`。 */
  kind?: 'note' | 'task';
}

/** 周期笔记设置(默认关闭)。 */
export interface NoteTemplateConfig {
  daily_enabled: boolean;
  daily_template: string;
  daily_title: string;
  weekly_enabled: boolean;
  weekly_template: string;
  weekly_title: string;
}

export interface NoteTemplateOverview {
  templates: NoteTemplate[];
  config: NoteTemplateConfig;
}

export const noteTemplateList = () => invoke<NoteTemplateOverview>('note_template_list');

export const noteTemplateSave = (template: NoteTemplateInput) =>
  invoke<NoteTemplate>('note_template_save', { template });

export const noteTemplateDelete = (id: string) => invoke<void>('note_template_delete', { id });

/** 从模板新建笔记;title 为空用模板名,selection 填充 {{selection}}。 */
export const noteTemplateCreate = (templateId: string, title: string | null, selection: string | null) =>
  invoke<NoteDoc>('note_template_create', { templateId, title, selection });

export const noteTemplateConfigSave = (config: NoteTemplateConfig) =>
  invoke<NoteTemplateConfig>('note_template_config_save', { config });

// ============ P1-2 任务模板(B11) ============

/** 把任务模板应用到指定会话:渲染 body → 解析为 todo 条目 → 整表替换。返回条目数。 */
export const taskTemplateApply = (templateId: string, sessionId: string) =>
  invoke<number>('task_template_apply', { templateId, sessionId });

/** 把当前会话 todo 列表反向导出为新任务模板。 */
export const taskTemplateSaveFromTodos = (
  name: string,
  sessionId: string,
  description: string | null = null,
) => invoke<NoteTemplate>('task_template_save_from_todos', { name, sessionId, description });
