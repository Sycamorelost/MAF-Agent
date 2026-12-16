import { describe, expect, it } from 'vitest';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { DiagnosticsCardView } from './DiagnosticsCard';
import type { DiagnosticsBundle } from '../../lib/ipc/diagnostics';

function bundle(over: Partial<DiagnosticsBundle> = {}): DiagnosticsBundle {
  return {
    path: 'D:/data/diagnostics/diagnostics-20261209-101010-abcdef.zip',
    name: 'diagnostics-20261209-101010-abcdef.zip',
    bytes: 2048,
    files: 4,
    redactions: 3,
    ...over,
  };
}

describe('DiagnosticsCardView', () => {
  it('默认展示入口与范围说明', () => {
    const html = renderToStaticMarkup(createElement(DiagnosticsCardView, {}));
    expect(html).toContain('崩溃日志与诊断包');
    expect(html).toContain('生成诊断包');
    expect(html).toContain('不含密钥、附件与会话正文');
  });

  it('生成后展示文件名、大小、文件数与脱敏次数', () => {
    const html = renderToStaticMarkup(createElement(DiagnosticsCardView, { result: bundle() }));
    expect(html).toContain('diagnostics-20261209-101010-abcdef.zip');
    expect(html).toContain('2.0 KB');
    expect(html).toContain('4 个文件');
    expect(html).toContain('脱敏 3 处');
  });

  it('生成中禁用按钮,失败时展示原因', () => {
    const html = renderToStaticMarkup(
      createElement(DiagnosticsCardView, { creating: true, error: '创建诊断包失败:磁盘已满' }),
    );
    expect(html).toContain('正在生成…');
    expect(html).toContain('disabled=""');
    expect(html).toContain('磁盘已满');
  });
});
