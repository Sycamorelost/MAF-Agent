import { describe, expect, it } from 'vitest';
import type { AttachmentMeta } from '../lib/ipc';
import { readComposerDraft, writeComposerDraft } from './composerDrafts';

const att = (name: string): AttachmentMeta => ({
  name,
  path: `D:/att/${name}`,
  kind: 'other',
  size: 1,
  extracted_text: null,
});

describe('输入框草稿暂存', () => {
  it('按会话隔离保存与恢复', () => {
    writeComposerDraft('s1', { text: '你好', attachments: [att('a.zip')] });
    writeComposerDraft('s2', { text: '另一会话', attachments: [] });
    expect(readComposerDraft('s1')).toMatchObject({ text: '你好' });
    expect(readComposerDraft('s1').attachments).toHaveLength(1);
    expect(readComposerDraft('s2').text).toBe('另一会话');
    expect(readComposerDraft('s3')).toEqual({ text: '', attachments: [] });
    expect(readComposerDraft(undefined)).toEqual({ text: '', attachments: [] });
  });

  it('清空后删除,避免残留旧草稿', () => {
    writeComposerDraft('s4', { text: 'x', attachments: [] });
    writeComposerDraft('s4', { text: '', attachments: [] });
    expect(readComposerDraft('s4').text).toBe('');
  });
});
