// @vitest-environment jsdom
//! 产物卡片 → 弹层预览的回归。
//!
//! 实测踩过:弹层里的 PreviewHost 没传 fileInfo,而 deliverable 场景必须由调用方
//! 提供元信息,于是点开任何产物都显示"缺少 fileInfo",弹层等于永远打不开。
//! 这里钉住:缩略层与弹层都必须带 fileInfo。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../../stores/deliverables', () => ({
  useDeliverablesStore: () => undefined,
}));

vi.mock('../../lib/outputFiles', () => ({
  extractOutputFiles: () => [{ path: 'out/script.py', name: 'script.py', isImage: false }],
  outputBaseName: (p: string) => p.split('/').pop() ?? p,
}));

vi.mock('../../lib/ipc', () => ({
  fsOpen: () => Promise.resolve(),
  fsReveal: () => Promise.resolve(),
}));

// 只观察 props,不真的读盘
vi.mock('../preview/PreviewHost', () => ({
  PreviewHost: (p: { fileInfo?: unknown; level?: string }) => (
    <div
      data-testid="pv"
      data-level={p.level ?? 'docked'}
      data-has-info={p.fileInfo ? '1' : '0'}
    />
  ),
}));

import { OutputCards } from './OutputCards';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  localStorage.clear();
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

describe('OutputCards 预览弹层', () => {
  it('点产物后弹层的 PreviewHost 必须带 fileInfo', async () => {
    await act(async () => {
      root.render(<OutputCards content="见 out/script.py" sessionId="s1" messageId={1} />);
      await Promise.resolve();
    });
    const row = container.querySelector<HTMLElement>('.out-list-row')!;
    expect(row).not.toBeNull();

    await act(async () => {
      row.click();
      await Promise.resolve();
    });

    // 弹层通过 Portal 挂到 body(避开虚拟列表的 contain:layout 定位上下文)
    const views = [...document.querySelectorAll<HTMLElement>('[data-testid="pv"]')];
    expect(views.length).toBeGreaterThan(0);
    const docked = views.find((v) => v.dataset.level === 'docked');
    expect(docked).toBeDefined();
    expect(docked!.dataset.hasInfo).toBe('1');
  });
});
