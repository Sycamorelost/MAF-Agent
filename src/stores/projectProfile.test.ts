//! 项目画像 store 的冻结测试:
//! - 同一 root 只拉一次(计划页/运行页共享,不重复 IPC)
//! - force 会先清后端缓存再拉取
//! - 失败只置 error,不覆盖已成功加载的画像
//! - suggestDevCommand 只挑真实存在的脚本

import { beforeEach, describe, expect, it, vi } from 'vitest';

const profileMock = vi.fn();
const clearMock = vi.fn();

vi.mock('../lib/ipc/devworkbench', () => ({
  devProjectProfile: (...a: unknown[]) => profileMock(...a),
  devProjectProfileClearCache: (...a: unknown[]) => clearMock(...a),
}));

import { suggestDevCommand, useProjectProfileStore } from './projectProfile';
import type { ProjectProfile } from '../lib/devworkbench/types';

const make = (root: string): ProjectProfile => ({
  root,
  package_manager: 'pnpm',
  lockfile: 'pnpm-lock.yaml',
  is_monorepo: false,
  apps: [
    {
      dir: '.',
      name: 'demo',
      manager: 'pnpm',
      scripts: { dev: 'vite' },
      frameworks: ['React'],
      port: 5173,
    },
  ],
  missing: ['缺少 `test` 脚本'],
  has_agents_md: true,
  has_claude_md: false,
  has_skills_dir: false,
  env_keys: ['API_KEY'],
  env_sample: '.env.example',
  generated_at_ms: 1,
  cache_key: 'k',
});

beforeEach(() => {
  profileMock.mockReset();
  clearMock.mockReset();
  useProjectProfileStore.setState({ byRoot: {} });
});

describe('projectProfile store', () => {
  it('同一 root 只拉一次', async () => {
    profileMock.mockResolvedValue(make('D:/repo'));
    await useProjectProfileStore.getState().load('D:/repo');
    await useProjectProfileStore.getState().load('D:/repo');
    expect(profileMock).toHaveBeenCalledTimes(1);
    expect(useProjectProfileStore.getState().byRoot['D:/repo'].profile?.package_manager).toBe('pnpm');
  });

  it('force 会先清后端缓存再重新拉取', async () => {
    profileMock.mockResolvedValue(make('D:/repo'));
    await useProjectProfileStore.getState().load('D:/repo');
    await useProjectProfileStore.getState().load('D:/repo', true);
    expect(clearMock).toHaveBeenCalledTimes(1);
    expect(profileMock).toHaveBeenCalledTimes(2);
  });

  it('失败只置 error,不覆盖旧画像', async () => {
    profileMock.mockResolvedValueOnce(make('D:/repo'));
    await useProjectProfileStore.getState().load('D:/repo');
    profileMock.mockRejectedValueOnce(new Error('目录不存在'));
    await useProjectProfileStore.getState().load('D:/repo', true);
    const entry = useProjectProfileStore.getState().byRoot['D:/repo'];
    expect(entry.error).toContain('目录不存在');
    expect(entry.profile?.root).toBe('D:/repo');
  });

  it('root 为空不发 IPC', async () => {
    await useProjectProfileStore.getState().load(null);
    expect(profileMock).not.toHaveBeenCalled();
  });
});

describe('suggestDevCommand', () => {
  it('优先 dev 脚本并带上端口', () => {
    expect(suggestDevCommand(make('D:/repo'))).toEqual({ command: 'corepack pnpm run dev', port: 5173 });
  });

  it('子应用要切到自己的目录', () => {
    const p = make('D:/repo');
    p.apps[0] = { ...p.apps[0], dir: 'apps/web' };
    expect(suggestDevCommand(p)?.command).toBe('cd apps/web && corepack pnpm run dev');
  });

  it('没有 dev/start 脚本时返回 null', () => {
    const p = make('D:/repo');
    p.apps[0] = { ...p.apps[0], scripts: {} };
    expect(suggestDevCommand(p)).toBeNull();
  });
});
