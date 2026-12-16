// @vitest-environment jsdom
//! W2.3 二进制登记卡交互测试:加载已落盘登记、手动检测、锁定 npx 版本。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { BinaryEntry, BinaryRegistryView } from '../../lib/ipc/mcp';

const mocks = vi.hoisted(() => ({
  registry: vi.fn(),
  scan: vi.fn(),
  pin: vi.fn(),
}));

vi.mock('../../lib/ipc/mcp', () => ({
  mcpBinaryRegistry: mocks.registry,
  mcpScanBinaries: mocks.scan,
  mcpPinNpx: mocks.pin,
}));

import { BinaryRegistryCard } from './BinaryRegistryCard';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function entry(over: Partial<BinaryEntry>): BinaryEntry {
  return {
    server: '联网搜索',
    command: 'npx',
    path: 'C:\\Program Files\\nodejs\\npx.cmd',
    version: '10.9.0',
    version_error: '',
    sha256: 'abcdef0123456789',
    previous_sha256: '',
    hash_changed: false,
    status: 'ok',
    package: 'agent-search-mcp',
    package_spec: 'agent-search-mcp@latest',
    package_version: '0.2.7',
    pinned: false,
    message: '',
    updated_at: '2026-12-09T10:00:00+08:00',
    ...over,
  };
}

const view = (servers: BinaryEntry[]): BinaryRegistryView => ({ servers });

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  mocks.registry.mockReset().mockResolvedValue(view([entry({})]));
  mocks.scan.mockReset().mockResolvedValue(view([entry({ version: '10.9.1' })]));
  mocks.pin.mockReset().mockResolvedValue(
    view([
      entry({
        package_spec: 'agent-search-mcp@0.2.7',
        pinned: true,
      }),
    ]),
  );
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
    root.render(<BinaryRegistryCard />);
    await Promise.resolve();
  });
}

function clickByText(text: string) {
  const btn = Array.from(container.querySelectorAll('button')).find((b) =>
    (b.textContent ?? '').includes(text),
  );
  if (!btn) throw new Error(`找不到按钮:${text}`);
  act(() => btn.click());
}

describe('BinaryRegistryCard', () => {
  it('启动时读取已落盘登记,不自动执行检测', async () => {
    await renderCard();
    expect(mocks.registry).toHaveBeenCalledTimes(1);
    expect(mocks.scan).not.toHaveBeenCalled();
    expect(container.textContent).toContain('agent-search-mcp@latest');
    expect(container.textContent).toContain('未锁定');
  });

  it('点击重新检测后展示新版本,不触发锁定', async () => {
    await renderCard();
    clickByText('重新检测');
    await act(async () => {
      await Promise.resolve();
    });
    expect(mocks.scan).toHaveBeenCalledTimes(1);
    expect(mocks.pin).not.toHaveBeenCalled();
    expect(container.textContent).toContain('10.9.1');
  });

  it('点击锁定版本调用后端并展示已锁定', async () => {
    await renderCard();
    clickByText('锁定版本');
    await act(async () => {
      await Promise.resolve();
    });
    expect(mocks.pin).toHaveBeenCalledWith('联网搜索');
    expect(container.textContent).toContain('agent-search-mcp@0.2.7');
    expect(container.textContent).toContain('已锁定');
    expect(container.textContent).not.toContain('未锁定');
  });

  it('后端报错时展示可读原因', async () => {
    mocks.pin.mockRejectedValueOnce('本地 npm 缓存未找到 `agent-search-mcp` 的已安装版本');
    await renderCard();
    clickByText('锁定版本');
    await act(async () => {
      await Promise.resolve();
    });
    expect(container.textContent).toContain('操作失败');
    expect(container.textContent).toContain('本地 npm 缓存未找到');
  });
});
