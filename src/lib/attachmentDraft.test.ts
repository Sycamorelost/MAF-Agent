import { describe, expect, it } from 'vitest';
import type { AttachmentMeta } from './ipc';
import { attachmentDraftKey, mergeAttachmentDraft } from './attachmentDraft';

const meta = (over: Partial<AttachmentMeta> = {}): AttachmentMeta => ({
  name: 'a.png',
  path: 'D:\\Att\\S1\\a.png',
  kind: 'image',
  size: 10,
  extracted_text: null,
  ...over,
});

describe('附件草稿身份', () => {
  it('同一资产重复导入只保留一项，并保留首次展示名', () => {
    const first = meta({ asset_id: 'sha-a', name: '原始.png' });
    const alias = meta({ asset_id: 'sha-a', name: '别名.png', path: 'D:\\other.png' });
    expect(mergeAttachmentDraft([first], [alias])).toEqual([first]);
  });

  it('无资产身份的历史草稿按规范化路径去重', () => {
    const first = meta();
    expect(attachmentDraftKey(first)).toBe(attachmentDraftKey(meta({ path: 'd:/att/s1/a.png' })));
    expect(mergeAttachmentDraft([first], [meta({ path: 'd:/att/s1/a.png' })])).toHaveLength(1);
  });

  it('不同资产与同名不同内容不会被误合并', () => {
    const first = meta({ asset_id: 'sha-a' });
    const second = meta({ asset_id: 'sha-b', path: 'D:\\Att\\S2\\a.png' });
    expect(mergeAttachmentDraft([first], [second])).toEqual([first, second]);
  });

  it('相同内容的独立副本按不同 copy id 保留为两项', () => {
    const shared = meta({ asset_id: 'sha-a' });
    const copy = meta({
      asset_id: 'copy:7e5081ec-87af-4b0e-b593-d3f0d38f95c8',
      path: 'D:\\Att\\copies\\copy-a.png',
    });
    expect(mergeAttachmentDraft([shared], [copy])).toEqual([shared, copy]);
    expect(mergeAttachmentDraft([shared, copy], [copy])).toEqual([shared, copy]);
  });
});
