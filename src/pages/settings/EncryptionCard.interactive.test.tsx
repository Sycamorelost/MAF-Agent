// @vitest-environment jsdom
//! W2.5 加密卡交互测试:读取状态、保存开关、错误提示。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { EncryptionStatus } from '../../lib/ipc/encryption';

const mocks = vi.hoisted(() => ({
  get: vi.fn(),
  save: vi.fn(),
}));

vi.mock('../../lib/ipc/encryption', () => ({
  encryptionSettingsGet: mocks.get,
  encryptionSettingsSave: mocks.save,
}));

import { EncryptionCard } from './EncryptionCard';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const off: EncryptionStatus = { enabled: false, encrypted: 0, total: 5 };
const on: EncryptionStatus = { enabled: true, encrypted: 5, total: 5 };

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  mocks.get.mockReset().mockResolvedValue(off);
  mocks.save.mockReset().mockResolvedValue(on);
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

async function renderCard() {
  await act(async () => {
    root.render(<EncryptionCard />);
    await Promise.resolve();
    await Promise.resolve();
  });
}

async function flush() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

describe('EncryptionCard', () => {
  it('启动时读取状态,默认关闭', async () => {
    await renderCard();
    expect(mocks.get).toHaveBeenCalledTimes(1);
    expect(container.textContent).toContain('已加密 0 / 5 条记忆');
    const box = container.querySelector<HTMLInputElement>('input[type="checkbox"]');
    expect(box?.checked).toBe(false);
  });

  it('勾选后保存会把启用状态发给后端并刷新提示', async () => {
    await renderCard();
    const box = container.querySelector<HTMLInputElement>('input[type="checkbox"]')!;
    act(() => box.click());
    const btn = Array.from(container.querySelectorAll('button')).find((b) =>
      (b.textContent ?? '').includes('保存设置'),
    )!;
    act(() => btn.click());
    await flush();
    expect(mocks.save).toHaveBeenCalledWith({ enabled: true });
    expect(container.textContent).toContain('已开启加密');
    expect(container.textContent).toContain('已加密 5 / 5 条记忆');
  });

  it('保存失败时展示原因且开关保持用户选择', async () => {
    mocks.save.mockRejectedValueOnce('解密记忆字段失败:密钥不匹配');
    await renderCard();
    const box = container.querySelector<HTMLInputElement>('input[type="checkbox"]')!;
    act(() => box.click());
    const btn = Array.from(container.querySelectorAll('button')).find((b) =>
      (b.textContent ?? '').includes('保存设置'),
    )!;
    act(() => btn.click());
    await flush();
    expect(container.textContent).toContain('操作失败');
    expect(container.textContent).toContain('密钥不匹配');
    expect(box.checked).toBe(true);
  });
});
