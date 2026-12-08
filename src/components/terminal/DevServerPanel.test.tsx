// @vitest-environment node
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { DevServerPanel } from './DevServerPanel';

vi.mock('../../lib/ipc/devserver', () => ({
  devServerList: () => Promise.resolve([]),
  devServerStart: () => Promise.resolve({}),
  devServerStop: () => Promise.resolve(undefined),
  devServerStatus: () => Promise.resolve({}),
}));
vi.mock('../../lib/ipc/devverify', () => ({
  devHttpProbe: () => Promise.resolve({ ok: true }),
}));

// 冻结一份双应用画像,验证「多应用时出现选择器」而不是靠真实扫描
const profile = {
  root: 'D:/repo',
  package_manager: 'pnpm',
  lockfile: 'pnpm-lock.yaml',
  is_monorepo: true,
  apps: [
    { dir: '.', name: 'root', manager: 'pnpm', scripts: { dev: 'vite' }, frameworks: [], port: null },
    { dir: 'packages/web', name: 'web', manager: 'pnpm', scripts: { dev: 'vite build' }, frameworks: [], port: 5173 },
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
vi.mock('../../stores/projectProfile', () => ({
  useProjectProfileStore: (sel: (s: unknown) => unknown) =>
    sel({ byRoot: { 'D:/repo': { profile } }, load: () => Promise.resolve() }),
}));

describe('DevServerPanel', () => {
  it('渲染空状态与启动表单,不抛错', () => {
    const html = renderToStaticMarkup(<DevServerPanel cwd={null} />);
    expect(html).toContain('启动');
    /* 没有工作区时只留一行原因,不再重复「暂无开发服务器」 */
    expect(html).toContain('尚未打开工作区');
    expect(html).toContain('devserver-panel');
  });

  it('未打开工作区时仍渲染(提示由交互触发)', () => {
    const html = renderToStaticMarkup(<DevServerPanel cwd="D:/repo" />);
    expect(html).toContain('devserver-form');
    expect(html).toContain('placeholder');
  });

  it('多应用时渲染应用选择器,并显示实际启动目录', () => {
    const html = renderToStaticMarkup(<DevServerPanel cwd="D:/repo" />);
    expect(html).toContain('data-testid="dev-app-select"');
    expect(html).toContain('packages/web');
    expect(html).toContain('D:/repo');
  });
});
