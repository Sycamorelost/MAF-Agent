//! C5 交付清单的冻结测试:缺什么就报什么。

import { describe, expect, it } from 'vitest';
import { checkDelivery } from './deliveryChecklist';
import type { DeliverableDto } from '../ipc/deliverable';

const d = (over: Partial<DeliverableDto>): DeliverableDto => ({
  id: 1,
  session_id: 's1',
  message_id: null,
  kind: 'file',
  path: 'src/App.tsx',
  name: 'App.tsx',
  mime: null,
  size: 10,
  note: null,
  created: '2026-01-01',
  ...over,
});

describe('checkDelivery', () => {
  it('全部缺失时四项都出现在 missing', () => {
    const r = checkDelivery([]);
    expect(r.missing).toEqual(['source', 'readme', 'run', 'screenshot']);
  });

  it('按真实产物字段匹配类别', () => {
    const r = checkDelivery([
      d({ path: 'src/App.tsx', name: 'App.tsx' }),
      d({ id: 2, path: 'README.md', name: 'README.md', kind: 'doc' }),
      d({ id: 3, path: 'docs/run.md', name: '运行说明.md', kind: 'doc' }),
      d({ id: 4, path: 'shot.png', name: 'shot.png', kind: 'image' }),
    ]);
    expect(r.missing).toEqual([]);
    expect(r.rows.find((x) => x.key === 'screenshot')?.evidence).toEqual(['shot.png']);
  });

  it('场景要求的额外类别也参与缺失判断', () => {
    const r = checkDelivery([d({ path: 'a.csv', name: 'a.csv', kind: 'sheet' })], ['source', 'data']);
    expect(r.missing).toEqual(['source']);
  });

  it('截图工具不可用时截图降级为建议,不计缺失', () => {
    const r = checkDelivery([], undefined, { screenshotTool: false });
    expect(r.missing).toEqual(['source', 'readme', 'run']);
    expect(r.degraded).toEqual(['screenshot']);
    expect(r.rows.find((x) => x.key === 'screenshot')?.present).toBe(false);
  });

  it('截图工具可用时截图仍是必备项', () => {
    const r = checkDelivery([], undefined, { screenshotTool: true });
    expect(r.missing).toContain('screenshot');
    expect(r.degraded).toEqual([]);
  });

  it('可复现项按 model_manifest.json 或备注识别', () => {
    const byName = checkDelivery(
      [d({ path: 'out/model_manifest.json', name: 'model_manifest.json' })],
      ['reproducible'],
    );
    expect(byName.missing).toEqual([]);
    const byNote = checkDelivery([d({ note: '结果可复现，重跑一致' })], ['reproducible']);
    expect(byNote.missing).toEqual([]);
    const absent = checkDelivery([d({ note: null })], ['reproducible']);
    expect(absent.missing).toEqual(['reproducible']);
  });
});
