//! 验证步骤规划的冻结测试。
//! 关键不变量:缺脚本 → command=null;有脚本但未运行 → 仍是 not_run;根应用优先。

import { describe, expect, it } from 'vitest';
import { planVerifySteps } from './verifySteps';
import type { ProjectProfile } from './types';

const profile = (over: Partial<ProjectProfile> = {}): ProjectProfile => ({
  root: 'D:/repo',
  package_manager: 'pnpm',
  lockfile: 'pnpm-lock.yaml',
  is_monorepo: false,
  apps: [
    {
      dir: '.',
      name: 'root',
      manager: 'pnpm',
      scripts: { dev: 'vite', test: 'vitest run' },
      frameworks: ['React'],
      port: 1420,
    },
    {
      dir: 'apps/web',
      name: 'web',
      manager: 'pnpm',
      scripts: { build: 'vite build', test: 'vitest' },
      frameworks: ['React'],
      port: null,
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
  ...over,
});

describe('planVerifySteps', () => {
  it('只把真实存在的脚本变成可运行命令', () => {
    const steps = planVerifySteps(profile());
    const test = steps.find((s) => s.key === 'test');
    const build = steps.find((s) => s.key === 'build');
    expect(test?.command).toBe('corepack pnpm run test');
    // 根应用没有 build → 不可运行(即使子应用有,也不越权替子应用跑)
    expect(build?.command).toBeNull();
    expect(build?.label).toContain('未发现');
  });

  it('推荐的步骤只包含可运行项', () => {
    const steps = planVerifySteps(profile());
    expect(steps.filter((s) => s.recommended).map((s) => s.key)).toEqual(['test']);
  });

  it('画像为空时不给任何步骤(不能伪装成通过)', () => {
    expect(planVerifySteps(null)).toEqual([]);
  });

  it('没有根应用时退回第一个有脚本的应用,并切到其目录', () => {
    const p = profile();
    p.apps = [p.apps[1]];
    const steps = planVerifySteps(p);
    expect(steps.find((s) => s.key === 'build')?.command).toBe('cd apps/web && corepack pnpm run build');
  });

  it('完全不认识的技术栈返回"未发现"而不是乱猜命令', () => {
    const p = profile();
    p.apps = [{ ...p.apps[0], scripts: {} }];
    const steps = planVerifySteps(p);
    expect(steps.every((s) => s.command === null)).toBe(true);
  });
});
