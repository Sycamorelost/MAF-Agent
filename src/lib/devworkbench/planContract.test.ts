//! C1 计划契约化的冻结测试:
//! - 有命令 → command 检查;只有文件 → file 检查;都没有 → manual(不美化覆盖率)
//! - 批准后的验证步骤只来自真实命令,并去掉重复命令

import { describe, expect, it } from 'vitest';
import { buildPlanContract, contractVerifySpecs, normalizeCommand } from './planContract';
import type { DevPlan } from './types';

const plan: DevPlan = {
  goal: '给设置页加主题切换',
  constraints: ['不改后端'],
  out_of_scope: [],
  tasks: [
    {
      id: 't1',
      title: '实现切换按钮',
      files: ['src/pages/settings/ThemeCard.tsx'],
      depends_on: [],
      acceptance: ['`pnpm run typecheck` 通过', 'src/pages/settings/ThemeCard.tsx 存在切换按钮'],
      status: 'planned',
    },
    {
      id: 't2',
      title: '验收视觉',
      files: [],
      depends_on: ['t1'],
      acceptance: ['页面看起来协调'],
      status: 'planned',
    },
  ],
};

describe('buildPlanContract', () => {
  it('把命令/文件/人工验收分别归类', () => {
    const c = buildPlanContract(plan);
    expect(c.checks.map((x) => x.kind)).toEqual(['command', 'file', 'manual']);
    expect(c.checks[0].command).toBe('pnpm run typecheck');
    expect(c.checks[1].files).toContain('src/pages/settings/ThemeCard.tsx');
    expect(c.checks[2].reason).toContain('人工确认');
  });

  it('覆盖率只统计可执行检查', () => {
    const c = buildPlanContract(plan);
    expect(c.executable).toBe(2);
    expect(c.manual).toBe(1);
    expect(c.coverage).toBeCloseTo(2 / 3);
  });

  it('没有验收标准时不伪造覆盖率', () => {
    const c = buildPlanContract({ ...plan, tasks: [{ ...plan.tasks[0], acceptance: [] }] });
    expect(c.checks).toEqual([]);
    expect(c.coverage).toBe(0);
  });
});

describe('contractVerifySpecs', () => {
  it('只输出命令检查,并带上契约标签', () => {
    const specs = contractVerifySpecs(buildPlanContract(plan));
    expect(specs).toHaveLength(1);
    expect(specs[0].command).toBe('pnpm run typecheck');
    expect(specs[0].label).toContain('契约');
    expect(specs[0].recommended).toBe(true);
  });

  it('契约为空时不生成步骤', () => {
    expect(contractVerifySpecs(null)).toEqual([]);
  });
});

describe('normalizeCommand', () => {
  it('去掉 corepack 前缀后可与脚本步骤去重', () => {
    expect(normalizeCommand('corepack pnpm run test')).toBe('pnpm run test');
    expect(normalizeCommand('  npm   run build ')).toBe('npm run build');
  });
});
