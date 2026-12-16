// @vitest-environment jsdom
//! P7 影响面:直接/间接依赖分开计数,列表标注跳数,未解析文件可见。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../../lib/ipc', () => ({
  checkpointList: vi.fn(),
  impactAnalyze: vi.fn(),
}));

import * as ipc from '../../lib/ipc';
import { ImpactBlock } from './ImpactBlock';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
  vi.mocked(ipc.checkpointList).mockResolvedValue([{ files: [{ rel: 'src/a.ts' }] }] as never);
  vi.mocked(ipc.impactAnalyze).mockResolvedValue({
    changed: ['src/a.ts'],
    dependents: [
      { path: 'src/b.ts', via: ['src/a.ts'], depth: 1 },
      { path: 'src/c.ts', via: ['src/b.ts'], depth: 2 },
    ],
    tests: ['src/a.test.ts'],
    confidence: 'high',
    scanned: 10,
    unresolved: [],
    max_depth: 2,
  });
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.clearAllMocks();
});

const mount = async () => {
  await act(async () => {
    root.render(<ImpactBlock sessionId="s1" />);
    await Promise.resolve();
  });
};

describe('ImpactBlock', () => {
  it('直接与间接依赖分开计数', async () => {
    await mount();
    expect(container.textContent).toContain('直接 1');
    expect(container.textContent).toContain('间接 1');
  });

  it('受影响列表标注间接跳数', async () => {
    await mount();
    const btn = [...container.querySelectorAll('button')].find((b) =>
      b.textContent?.includes('查看受影响文件'),
    );
    expect(btn).toBeTruthy();
    await act(async () => {
      btn!.click();
      await Promise.resolve();
    });
    expect(container.textContent).toContain('src/c.ts');
    expect(container.textContent).toContain('第 2 跳');
  });

  it('未解析的变更文件显式列出', async () => {
    vi.mocked(ipc.impactAnalyze).mockResolvedValue({
      changed: ['src/missing.ts'],
      dependents: [],
      tests: [],
      confidence: 'medium',
      scanned: 10,
      unresolved: ['src/missing.ts'],
      max_depth: 2,
    });
    await mount();
    expect(container.textContent).toContain('未纳入扫描');
    expect(container.textContent).toContain('src/missing.ts');
  });
});
