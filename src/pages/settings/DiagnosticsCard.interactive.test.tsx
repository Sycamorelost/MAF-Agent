// @vitest-environment jsdom
//! W2.6 诊断包卡交互测试:点击生成、展示结果、错误提示。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { DiagnosticsBundle } from '../../lib/ipc/diagnostics';

const mocks = vi.hoisted(() => ({ create: vi.fn() }));

vi.mock('../../lib/ipc/diagnostics', () => ({
  createDiagnosticsBundle: mocks.create,
}));

import { DiagnosticsCard } from './DiagnosticsCard';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const report: DiagnosticsBundle = {
  path: 'D:/data/diagnostics/diagnostics-1.zip',
  name: 'diagnostics-1.zip',
  bytes: 1024,
  files: 3,
  redactions: 2,
};

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  mocks.create.mockReset().mockResolvedValue(report);
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

async function flush() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

function button(): HTMLButtonElement {
  return Array.from(container.querySelectorAll('button')).find((b) =>
    (b.textContent ?? '').includes('生成'),
  )!;
}

describe('DiagnosticsCard', () => {
  it('点击生成后调用后端并展示结果', async () => {
    act(() => root.render(<DiagnosticsCard />));
    await flush();
    act(() => button().click());
    await flush();
    expect(mocks.create).toHaveBeenCalledTimes(1);
    expect(container.textContent).toContain('diagnostics-1.zip');
    expect(container.textContent).toContain('1.0 KB');
    expect(container.textContent).toContain('脱敏 2 处');
  });

  it('生成失败时展示原因且可再次尝试', async () => {
    mocks.create.mockRejectedValueOnce('创建诊断包失败:磁盘已满');
    act(() => root.render(<DiagnosticsCard />));
    await flush();
    act(() => button().click());
    await flush();
    expect(container.textContent).toContain('生成失败');
    expect(container.textContent).toContain('磁盘已满');
    expect(button().disabled).toBe(false);
  });
});
