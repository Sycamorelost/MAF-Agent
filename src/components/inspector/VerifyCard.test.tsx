// @vitest-environment jsdom
//! 验证卡冻结测试:初始结论必须是「未运行」,且步骤来自真实脚本。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../../lib/ipc/devworkbench', () => ({
  devProjectProfile: vi.fn(),
  devProjectProfileClearCache: vi.fn(),
}));
vi.mock('../../lib/ipc/devserver', () => ({
  devServerStart: vi.fn(),
  devServerStatus: vi.fn(),
  devServerStop: vi.fn(),
  devServerList: vi.fn(),
}));

import { VerifyCard } from './VerifyCard';
import { useProjectProfileStore } from '../../stores/projectProfile';
import type { ProjectProfile } from '../../lib/devworkbench/types';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const profile: ProjectProfile = {
  root: 'D:/repo',
  package_manager: 'pnpm',
  lockfile: 'pnpm-lock.yaml',
  is_monorepo: false,
  apps: [
    {
      dir: '.',
      name: 'demo',
      manager: 'pnpm',
      scripts: { dev: 'vite', test: 'vitest run' },
      frameworks: ['React'],
      port: 1420,
    },
  ],
  missing: [],
  has_agents_md: false,
  has_claude_md: false,
  has_skills_dir: false,
  env_keys: [],
  env_sample: null,
  generated_at_ms: 0,
  cache_key: 'k',
};

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  useProjectProfileStore.setState({
    byRoot: { 'D:/repo': { profile, loading: false, error: null } },
  });
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

describe('VerifyCard', () => {
  it('未运行时结论是「未运行」,不伪装通过', async () => {
    await act(() => {
      root.render(<VerifyCard root="D:/repo" />);
      return Promise.resolve();
    });
    expect(container.textContent).toContain('未运行');
    expect(container.textContent).not.toContain('验证通过');
  });

  it('列出真实脚本步骤,并标记缺失脚本', async () => {
    await act(() => {
      root.render(<VerifyCard root="D:/repo" />);
      return Promise.resolve();
    });
    expect(container.textContent).toContain('单元测试');
    expect(container.textContent).toContain('构建(未发现脚本)');
  });

  it('没有工作区时不渲染步骤', async () => {
    await act(() => {
      root.render(<VerifyCard root={null} />);
      return Promise.resolve();
    });
    expect(container.textContent).toContain('未运行');
  });
});
