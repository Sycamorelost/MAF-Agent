import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(() => Promise.resolve(null)),
}));

import { invoke } from '@tauri-apps/api/core';
import {
  noteTemplateConfigSave,
  noteTemplateCreate,
  noteTemplateDelete,
  noteTemplateList,
  noteTemplateSave,
  taskTemplateApply,
  taskTemplateSaveFromTodos,
  type NoteTemplateConfig,
} from './noteTemplates';

const mocked = vi.mocked(invoke);

describe('noteTemplates IPC 封装', () => {
  it('命令名与参数对齐后端', () => {
    void noteTemplateList();
    void noteTemplateSave({
      id: '',
      name: '周报',
      description: '',
      tags: ['周报'],
      body: '# {{date}}',
      kind: 'note',
    });
    void noteTemplateDelete('tpl-1');
    void noteTemplateCreate('tpl-daily', null, '选中文本');
    const config: NoteTemplateConfig = {
      daily_enabled: true,
      daily_template: 'tpl-daily',
      daily_title: '日记 {{date}}',
      weekly_enabled: false,
      weekly_template: 'tpl-weekly',
      weekly_title: '周记 {{week}}',
    };
    void noteTemplateConfigSave(config);
    // P1-2 任务模板:应用 + 从清单保存
    void taskTemplateApply('tpl-task-daily', 's-1');
    void taskTemplateSaveFromTodos('每日清单', 's-1', '开工模板');

    expect(mocked).toHaveBeenNthCalledWith(1, 'note_template_list');
    expect(mocked).toHaveBeenNthCalledWith(2, 'note_template_save', {
      template: { id: '', name: '周报', description: '', tags: ['周报'], body: '# {{date}}', kind: 'note' },
    });
    expect(mocked).toHaveBeenNthCalledWith(3, 'note_template_delete', { id: 'tpl-1' });
    expect(mocked).toHaveBeenNthCalledWith(4, 'note_template_create', {
      templateId: 'tpl-daily',
      title: null,
      selection: '选中文本',
    });
    expect(mocked).toHaveBeenNthCalledWith(5, 'note_template_config_save', { config });
    expect(mocked).toHaveBeenNthCalledWith(6, 'task_template_apply', {
      templateId: 'tpl-task-daily',
      sessionId: 's-1',
    });
    expect(mocked).toHaveBeenNthCalledWith(7, 'task_template_save_from_todos', {
      name: '每日清单',
      sessionId: 's-1',
      description: '开工模板',
    });
  });
});
