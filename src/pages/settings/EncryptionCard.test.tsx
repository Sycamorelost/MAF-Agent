import { describe, expect, it } from 'vitest';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { EncryptionCardView } from './EncryptionCard';
import type { EncryptionStatus } from '../../lib/ipc/encryption';

function status(over: Partial<EncryptionStatus>): EncryptionStatus {
  return { enabled: false, encrypted: 0, total: 0, ...over };
}

describe('EncryptionCardView', () => {
  it('默认关闭并展示加密覆盖数量', () => {
    const html = renderToStaticMarkup(
      createElement(EncryptionCardView, { status: status({ total: 8, encrypted: 3 }), enabled: false }),
    );
    expect(html).toContain('数据加密');
    expect(html).toContain('已关闭');
    expect(html).toContain('已加密 3 / 8 条记忆');
    expect(html).toContain('memory.md');
    expect(html).toContain('保存设置');
    expect(html).not.toContain('checked=""');
  });

  it('开启状态显示已开启且复选框选中', () => {
    const html = renderToStaticMarkup(
      createElement(EncryptionCardView, {
        status: status({ enabled: true, total: 2, encrypted: 2 }),
        enabled: true,
      }),
    );
    expect(html).toContain('已开启');
    expect(html).toContain('checked=""');
  });

  it('保存中禁用按钮与开关', () => {
    const html = renderToStaticMarkup(
      createElement(EncryptionCardView, {
        status: status({ total: 1 }),
        enabled: false,
        saving: true,
        message: '已关闭加密',
      }),
    );
    expect(html).toContain('正在处理…');
    expect(html).toContain('disabled=""');
    expect(html).toContain('已关闭加密');
  });

  it('后端错误展示可读原因', () => {
    const html = renderToStaticMarkup(
      createElement(EncryptionCardView, {
        status: status({}),
        enabled: false,
        error: '解密记忆字段失败:密钥不匹配',
      }),
    );
    expect(html).toContain('操作失败');
    expect(html).toContain('密钥不匹配');
  });
});
