// @vitest-environment jsdom
//! 统一操作栏的性能埋点(§9.2 preview.feedback)。
//!
//! 量的是"点了之后 UI 多久给反馈",所以记在下一帧,
//! 不跟着 handler 的异步时长跑(另存为/回滚可能几百毫秒,那是操作耗时不是反馈时延)。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { PreviewActionBar } from './PreviewActionBar';
import type { PreviewDescriptor } from '../../lib/preview/types';
import { perfTracker } from '../../lib/perf/marks';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const descriptor = {
  id: 'p1',
  name: 'a.md',
  mime: 'text/markdown',
  kind: 'deliverable',
  size: 10,
  version: 'v1',
  renderer: 'markdown',
  caps: {},
  warnings: [],
  available_actions: ['copy'],
} as unknown as PreviewDescriptor;

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  perfTracker.clear();
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.useRealTimers();
});

describe('PreviewActionBar 性能埋点', () => {
  it('点操作按钮后记一条 preview.feedback', async () => {
    vi.useFakeTimers();
    const copy = vi.fn();
    await act(async () => {
      root.render(<PreviewActionBar descriptor={descriptor} handlers={{ copy }} />);
      await Promise.resolve();
    });
    const button = container.querySelector<HTMLButtonElement>('button[title="复制"]')!;
    await act(async () => {
      button.click();
      await Promise.resolve();
    });
    expect(copy).toHaveBeenCalledTimes(1);
    expect(perfTracker.samples('preview.feedback')).toHaveLength(0);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(50);
    });
    expect(perfTracker.samples('preview.feedback')).toHaveLength(1);
  });

  it('handler 抛错不影响记账也不外抛', async () => {
    vi.useFakeTimers();
    const copy = vi.fn(() => {
      throw new Error('boom');
    });
    await act(async () => {
      root.render(<PreviewActionBar descriptor={descriptor} handlers={{ copy }} />);
      await Promise.resolve();
    });
    await act(async () => {
      container.querySelector<HTMLButtonElement>('button[title="复制"]')!.click();
      await Promise.resolve().then(() => Promise.resolve());
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(50);
    });
    expect(perfTracker.samples('preview.feedback')).toHaveLength(1);
  });
});
