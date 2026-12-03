import { describe, expect, it } from 'vitest';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { AttachmentEntry } from '../../lib/ipc';
import { AttachmentPickerActions, attachmentImportConfirmation } from './AttachmentCenterPicker';

const entry: AttachmentEntry = {
  message_id: 7,
  session_id: 's1',
  session_title: '季度复盘',
  branch_id: 'main',
  created: '2026-12-01T10:00:00Z',
  asset_id: 'sha-a',
  reference_count: 1,
  available: true,
  references: [],
  meta: {
    name: 'report.txt',
    path: 'D:\\att\\report.txt',
    kind: 'text',
    size: 6,
    extracted_text: '共享正文',
    chunk_count: 1,
  },
};
const noop = () => {};

describe('附件中心共享引用与独立副本入口', () => {
  it('同时提供默认共享导入和显式独立副本操作', () => {
    const html = renderToStaticMarkup(
      createElement(AttachmentPickerActions, {
        count: 1,
        busy: false,
        onClose: noop,
        onImport: noop,
        onCopy: noop,
      }),
    );
    expect(html).toContain('导入选中(1)');
    expect(html).toContain('复制为独立附件(1)');
  });

  it('独立副本确认明确提示额外物理文件与独立配额', () => {
    const confirm = attachmentImportConfirmation([entry], 'copy');
    expect(confirm.title).toBe('确认复制为独立附件');
    expect(confirm.confirmText).toBe('创建独立副本');
    expect(confirm.message).toContain('额外创建 1 份独立物理副本');
    expect(confirm.message).toContain('分别占用本会话附件数量与容量配额');
    expect(confirm.message).toContain('复用现有解析结果');
  });

  it('默认导入仍只创建共享引用', () => {
    const confirm = attachmentImportConfirmation([entry], 'reference');
    expect(confirm.title).toBe('确认导入附件');
    expect(confirm.message).toContain('只添加资产引用，不复制文件');
    expect(confirm.message).not.toContain('独立物理副本');
  });
});
