// @vitest-environment jsdom
//! PreviewHost × PreviewActionBar 集成:操作栏只渲染真正有 handler 的动作。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from 'vitest';

import { PreviewHost } from './PreviewHost';
import { fetchContent, previewGetAssetInfo } from '../../lib/preview/content';
import { fsOpen, fsReveal } from '../../lib/ipc/fs';
import { previewCache } from '../../lib/preview/cache';
import { perfTracker } from '../../lib/perf/marks';
import type { PreviewTarget } from '../../lib/preview/types';

vi.mock('../../lib/preview/content', () => ({
  fetchContent: vi.fn(),
  fetchOffice: vi.fn(),
  previewGetAssetInfo: vi.fn(),
  previewGetAssetInfoByPath: vi.fn(),
}));

vi.mock('../../lib/ipc/fs', () => ({
  fsOpen: vi.fn(),
  fsReveal: vi.fn(),
}));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const writeText = vi.fn().mockResolvedValue(undefined);

const deliverableTarget: PreviewTarget = {
  source: 'deliverable',
  deliverable_path: 'docs/a.md',
  session_id: 's1',
  display_name: 'a.md',
  requested_mode: 'auto',
};

let container: HTMLDivElement;
let root: Root;

async function flush(rounds = 4) {
  for (let i = 0; i < rounds; i++) {
    await act(async () => { await Promise.resolve(); });
  }
}

function btn(title: string): HTMLButtonElement | null {
  return container.querySelector<HTMLButtonElement>(`button[title="${title}"]`);
}

beforeEach(() => {
  previewCache.clear();
  perfTracker.clear();
  vi.clearAllMocks();
  Object.defineProperty(window.navigator, 'clipboard', {
    value: { writeText },
    configurable: true,
  });
  (fetchContent as Mock).mockResolvedValue({ kind: 'text', text: '# 标题', truncated: false });
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

describe('PreviewHost 操作栏集成', () => {
  it('只渲染已实现 handler 的按钮,不出现假按钮', async () => {
    await act(async () => {
      root.render(<PreviewHost target={deliverableTarget} fileInfo={{ size: 10, mime: 'text/markdown' }} />);
      await Promise.resolve();
    });
    await flush();

    expect(btn('复制')).not.toBeNull();
    expect(btn('外部打开')).not.toBeNull();
    expect(btn('定位目录')).not.toBeNull();
    expect(btn('刷新')).not.toBeNull();
    expect(btn('预览/源码')).not.toBeNull();
    // 无对应实现的动作不渲染
    expect(btn('另存为')).toBeNull();
    expect(btn('搜索')).toBeNull();
    expect(btn('放大')).toBeNull();
    expect(btn('上一页')).toBeNull();
  });

  it('外部打开与定位目录把路径和 session 传给 IPC', async () => {
    await act(async () => {
      root.render(<PreviewHost target={deliverableTarget} fileInfo={{ size: 10, mime: 'text/markdown' }} />);
      await Promise.resolve();
    });
    await flush();

    await act(async () => { btn('外部打开')!.click(); await Promise.resolve(); });
    expect(fsOpen).toHaveBeenCalledWith('docs/a.md', 's1');

    await act(async () => { btn('定位目录')!.click(); await Promise.resolve(); });
    expect(fsReveal).toHaveBeenCalledWith('docs/a.md', 's1');
  });

  it('复制取正文文本;刷新重新拉取内容', async () => {
    await act(async () => {
      root.render(<PreviewHost target={deliverableTarget} fileInfo={{ size: 10, mime: 'text/markdown' }} />);
      await Promise.resolve();
    });
    await flush();

    await act(async () => { btn('复制')!.click(); await Promise.resolve(); });
    expect(writeText).toHaveBeenCalledWith('# 标题');

    expect(fetchContent).toHaveBeenCalledTimes(1);
    await act(async () => { btn('刷新')!.click(); await Promise.resolve(); });
    await flush();
    expect(fetchContent).toHaveBeenCalledTimes(2);
  });

  it('源码/渲染切换改变操作栏标签', async () => {
    await act(async () => {
      root.render(<PreviewHost target={deliverableTarget} fileInfo={{ size: 10, mime: 'text/markdown' }} />);
      await Promise.resolve();
    });
    await flush();

    expect(btn('预览/源码')!.textContent).toBe('源码');
    await act(async () => { btn('预览/源码')!.click(); await Promise.resolve(); });
    expect(btn('预览/源码')!.textContent).toBe('渲染');
  });

  it('同一文件二次打开命中缓存:不重复取内容并记 preview.cached', async () => {
    await act(async () => {
      root.render(<PreviewHost target={deliverableTarget} fileInfo={{ size: 10, mime: 'text/markdown' }} />);
      await Promise.resolve();
    });
    await flush();
    expect(perfTracker.samples('preview.load')).toHaveLength(1);
    expect(perfTracker.samples('preview.cached')).toHaveLength(0);

    act(() => root.unmount());
    root = createRoot(container);
    await act(async () => {
      root.render(<PreviewHost target={deliverableTarget} fileInfo={{ size: 10, mime: 'text/markdown' }} />);
      await Promise.resolve();
    });
    await flush();

    expect(fetchContent).toHaveBeenCalledTimes(1);
    expect(perfTracker.samples('preview.cached')).toHaveLength(1);
  });

  it('附件场景用后端返回的物理路径做外部打开', async () => {
    (previewGetAssetInfo as Mock).mockResolvedValue({
      asset_id: 'a1',
      stored_path: 'C:\\vault\\a.md',
      display_name: 'a.md',
      mime: 'text/markdown',
      size: 10,
      mtime_ms: 1,
      available: true,
    });
    const attTarget: PreviewTarget = {
      source: 'attachment',
      asset_id: 'a1',
      display_name: 'a.md',
      requested_mode: 'auto',
    };
    await act(async () => {
      root.render(<PreviewHost target={attTarget} />);
      await Promise.resolve();
    });
    await flush();

    await act(async () => { btn('外部打开')!.click(); await Promise.resolve(); });
    expect(fsOpen).toHaveBeenCalledWith('C:\\vault\\a.md', null);
  });

  it('缩略层只渲染图片本体:不出现顶栏与操作栏', async () => {
    (fetchContent as Mock).mockResolvedValue({
      kind: 'dataUrl',
      dataUrl: 'data:image/png;base64,AAAA',
    });
    const imgTarget: PreviewTarget = {
      source: 'deliverable',
      deliverable_path: 'docs/a.png',
      session_id: 's1',
      display_name: 'a.png',
      requested_mode: 'auto',
    };
    await act(async () => {
      root.render(
        <PreviewHost target={imgTarget} fileInfo={{ size: 10, mime: 'image/png' }} level="thumb" />,
      );
      await Promise.resolve();
    });
    await flush();

    expect(container.querySelector('.pv-topbar')).toBeNull();
    expect(btn('复制')).toBeNull();
    expect(container.querySelector('.pv-image img')).not.toBeNull();
  });
});
