// @vitest-environment jsdom
//! W6 D-01 版本历史设置卡:默认关闭、保存开关/份数/间隔。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { VersionConfig } from '../../lib/ipc/docVersions';

const mocks = vi.hoisted(() => ({
  get: vi.fn(),
  save: vi.fn(),
}));

vi.mock('../../lib/ipc/docVersions', () => ({
  docVersionSettingsGet: mocks.get,
  docVersionSettingsSave: mocks.save,
}));

import { VersionHistoryCard } from './VersionHistoryCard';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let container: HTMLDivElement;
let root: Root;

const base: VersionConfig = { auto_snapshot: false, keep: 30, min_interval_minutes: 5 };

beforeEach(() => {
  mocks.get.mockReset().mockResolvedValue(base);
  mocks.save.mockReset().mockImplementation((cfg: VersionConfig) => Promise.resolve(cfg));
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

async function mount() {
  await act(async () => {
    root.render(<VersionHistoryCard />);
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

function buttonByText(text: string): HTMLButtonElement {
  const btn = Array.from(container.querySelectorAll('button')).find((b) =>
    (b.textContent ?? '').includes(text),
  );
  if (!btn) throw new Error(`未找到按钮: ${text}`);
  return btn;
}

describe('VersionHistoryCard', () => {
  it('读取设置后展示默认关闭与保留份数', async () => {
    await mount();
    expect(mocks.get).toHaveBeenCalled();
    expect(container.textContent).toContain('版本历史');
    const checkbox = container.querySelector<HTMLInputElement>('input[type="checkbox"]');
    expect(checkbox?.checked).toBe(false);
    const numbers = container.querySelectorAll<HTMLInputElement>('input[type="number"]');
    expect(numbers[0].value).toBe('30');
    expect(numbers[1].value).toBe('5');
  });

  it('开启自动快照并修改份数后保存', async () => {
    await mount();
    const checkbox = container.querySelector<HTMLInputElement>('input[type="checkbox"]');
    act(() => checkbox?.click());
    const numbers = container.querySelectorAll<HTMLInputElement>('input[type="number"]');
    act(() => {
      const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value')?.set;
      setter?.call(numbers[0], '12');
      numbers[0].dispatchEvent(new Event('input', { bubbles: true }));
    });
    act(() => buttonByText('保存设置').click());
    await flush();
    expect(mocks.save).toHaveBeenCalledWith({
      auto_snapshot: true,
      keep: 12,
      min_interval_minutes: 5,
    });
    expect(container.textContent).toContain('版本设置已保存');
  });
});
