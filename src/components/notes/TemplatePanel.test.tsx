// @vitest-environment jsdom
//! W6 D-02 模板面板:列表、从模板新建、编辑保存、删除、周期设置。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { NoteDoc, NoteTemplate, NoteTemplateConfig, NoteTemplateOverview } from '../../lib/ipc';

const mocks = vi.hoisted(() => ({
  list: vi.fn(),
  save: vi.fn(),
  remove: vi.fn(),
  create: vi.fn(),
  configSave: vi.fn(),
  confirm: vi.fn(),
}));

vi.mock('../../lib/ipc', () => ({
  noteTemplateList: mocks.list,
  noteTemplateSave: mocks.save,
  noteTemplateDelete: mocks.remove,
  noteTemplateCreate: mocks.create,
  noteTemplateConfigSave: mocks.configSave,
}));

vi.mock('../confirmService', () => ({
  uiConfirm: mocks.confirm,
}));

import { TemplatePanel } from './TemplatePanel';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const daily: NoteTemplate = {
  id: 'tpl-daily',
  name: '每日日记',
  description: '每日记录:重点、进展、待办',
  tags: ['日记', '每日'],
  body: '# {{date}}\n\n{{selection}}',
  builtin: true,
  kind: 'note',
  created: '2026-12-09T08:00:00+08:00',
  updated: '2026-12-09T08:00:00+08:00',
};

const meeting: NoteTemplate = {
  ...daily,
  id: 'tpl-1',
  name: '会议记录',
  description: '议题、结论、行动项',
  tags: ['会议'],
  builtin: false,
};

const config: NoteTemplateConfig = {
  daily_enabled: false,
  daily_template: 'tpl-daily',
  daily_title: '日记 {{date}}',
  weekly_enabled: false,
  weekly_template: 'tpl-daily',
  weekly_title: '周记 {{week}}',
};

const doc: NoteDoc = {
  id: 'daily-2026-12-09',
  title: '日记 2026-12-09',
  tags: ['日记'],
  created: '2026-12-09T08:00:00+08:00',
  updated: '2026-12-09T08:00:00+08:00',
  body: '# 2026-12-09\n\n选中的文本',
  path: 'D:/data/notes/daily-2026-12-09.md',
};

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  const overview: NoteTemplateOverview = { templates: [daily, meeting], config };
  mocks.list.mockReset().mockResolvedValue(overview);
  mocks.save.mockReset().mockResolvedValue({ ...meeting, id: 'tpl-new', name: '周报' });
  mocks.remove.mockReset().mockResolvedValue(undefined);
  mocks.create.mockReset().mockResolvedValue(doc);
  mocks.configSave.mockReset().mockImplementation((cfg: NoteTemplateConfig) => Promise.resolve(cfg));
  mocks.confirm.mockReset().mockResolvedValue(true);

  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

function click(el: Element | null) {
  if (!el) throw new Error('元素不存在');
  act(() => (el as HTMLElement).click());
}

function clickByText(text: string) {
  const btn = Array.from(container.querySelectorAll('button')).find((b) =>
    (b.textContent ?? '').includes(text),
  );
  if (!btn) throw new Error(`未找到按钮: ${text}`);
  click(btn);
}

function setValue(el: HTMLInputElement | HTMLTextAreaElement, value: string) {
  const proto =
    el instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
  const setter = Object.getOwnPropertyDescriptor(proto, 'value')?.set;
  act(() => {
    setter?.call(el, value);
    el.dispatchEvent(new Event('input', { bubbles: true }));
  });
}

async function flush() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
  });
}

async function mount(onCreated = vi.fn(), onClose = vi.fn(), selection?: string) {
  await act(async () => {
    root.render(<TemplatePanel selection={selection} onClose={onClose} onCreated={onCreated} />);
    await Promise.resolve();
    await Promise.resolve();
  });
  return { onCreated, onClose };
}

describe('TemplatePanel', () => {
  it('加载模板列表并展示内置标记与变量提示', async () => {
    await mount();
    expect(mocks.list).toHaveBeenCalledTimes(1);
    expect(container.textContent).toContain('每日日记');
    expect(container.textContent).toContain('会议记录');
    expect(container.textContent).toContain('内置');
    expect(container.textContent).toContain('{{selection}}');
  });

  it('从模板新建:传入选中的文本并回传新笔记', async () => {
    const { onCreated, onClose } = await mount(vi.fn(), vi.fn(), '选中的文本');
    expect(container.textContent).toContain('填入');
    clickByText('新建笔记');
    await flush();
    expect(mocks.create).toHaveBeenCalledWith('tpl-daily', null, '选中的文本');
    expect(onCreated).toHaveBeenCalledWith(doc);
    expect(onClose).toHaveBeenCalled();
  });

  it('新建模板:名称必填,保存后刷新列表', async () => {
    await mount();
    clickByText('新建模板');
    const saveBtn = Array.from(container.querySelectorAll('button')).find(
      (b) => b.textContent === '保存模板',
    );
    expect(saveBtn?.disabled).toBe(true);

    const nameInput = container.querySelector<HTMLInputElement>('.tpl-field input');
    if (!nameInput) throw new Error('缺少名称输入框');
    setValue(nameInput, '周报');
    await flush();
    clickByText('保存模板');
    await flush();

    expect(mocks.save).toHaveBeenCalledWith({
      id: '',
      name: '周报',
      description: '',
      tags: [],
      body: '',
    });
    expect(mocks.list).toHaveBeenCalledTimes(2);
    expect(container.textContent).toContain('已保存模板');
  });

  it('编辑模板带出原内容,保存时保留 id', async () => {
    await mount();
    const editBtn = container.querySelectorAll<HTMLButtonElement>('.tpl-acts .btn')[1];
    click(editBtn);
    const inputs = container.querySelectorAll<HTMLInputElement>('.tpl-field input');
    expect(inputs[0].value).toBe('每日日记');
    expect(inputs[2].value).toBe('日记, 每日');
    clickByText('保存模板');
    await flush();
    expect(mocks.save).toHaveBeenCalledWith({
      id: 'tpl-daily',
      name: '每日日记',
      description: '每日记录:重点、进展、待办',
      tags: ['日记', '每日'],
      body: '# {{date}}\n\n{{selection}}',
    });
  });

  it('删除模板需确认,删除后提示历史笔记保留', async () => {
    await mount();
    const delBtn = container.querySelector<HTMLButtonElement>('.tpl-acts .icon-btn.danger');
    click(delBtn);
    await flush();
    expect(mocks.confirm).toHaveBeenCalledTimes(1);
    expect(mocks.remove).toHaveBeenCalledWith('tpl-daily');
    expect(container.textContent).toContain('历史笔记保留');
  });

  it('取消删除不调用后端', async () => {
    mocks.confirm.mockResolvedValueOnce(false);
    await mount();
    click(container.querySelector<HTMLButtonElement>('.tpl-acts .icon-btn.danger'));
    await flush();
    expect(mocks.remove).not.toHaveBeenCalled();
  });

  it('开启每日笔记并保存周期设置', async () => {
    await mount();
    const dailyRow = container.querySelector<HTMLInputElement>('.tpl-row input[type="checkbox"]');
    click(dailyRow);
    clickByText('保存周期设置');
    await flush();
    expect(mocks.configSave).toHaveBeenCalledWith({ ...config, daily_enabled: true });
    expect(container.textContent).toContain('已保存周期设置');
  });

  it('列表读取失败展示可读错误', async () => {
    mocks.list.mockRejectedValueOnce(new Error('模板文件格式错误'));
    await mount();
    expect(container.textContent).toContain('模板文件格式错误');
  });

  it('保存模板失败展示错误并保留编辑态', async () => {
    mocks.save.mockRejectedValueOnce(new Error('模板名称不能为空'));
    await mount();
    clickByText('新建模板');
    const nameInput = container.querySelector<HTMLInputElement>('.tpl-field input');
    if (!nameInput) throw new Error('缺少名称输入框');
    setValue(nameInput, 'x');
    await flush();
    clickByText('保存模板');
    await flush();
    expect(container.textContent).toContain('模板名称不能为空');
    expect(container.querySelector('.tpl-editor')).toBeTruthy();
  });
});
