//! C6 脚手架的冻结测试:文件路径唯一、package.json 可解析、AGENTS.md 带首次验证命令。

import { describe, expect, it } from 'vitest';
import { scaffoldName, scaffoldProject } from './scaffold';

describe('scaffoldName', () => {
  it('归一为安全目录名', () => {
    expect(scaffoldName('My App v2')).toBe('my-app-v2');
    expect(scaffoldName('  ')).toBe('my-app');
  });
});

describe('scaffoldProject', () => {
  for (const kind of ['frontend', 'fullstack', 'script'] as const) {
    it(`${kind}:文件路径唯一且 package.json 合法`, () => {
      const plan = scaffoldProject(kind, 'demo');
      const paths = plan.files.map((f) => f.path);
      expect(new Set(paths).size).toBe(paths.length);
      const pkg = plan.files.find((f) => f.path === 'package.json');
      expect(pkg).toBeTruthy();
      expect(() => JSON.parse(pkg!.content)).not.toThrow();
      expect(plan.files.some((f) => f.path === 'AGENTS.md')).toBe(true);
      expect(plan.files.some((f) => f.path === 'README.md')).toBe(true);
      expect(plan.agents_md).toContain('## 命令');
      expect(plan.agents_md).toContain(plan.verify[0]);
      expect(plan.verify.length).toBeGreaterThan(0);
    });
  }

  it('全栈包含 API 入口与健康检查脚本', () => {
    const plan = scaffoldProject('fullstack', 'demo');
    const server = plan.files.find((f) => f.path === 'server/index.mjs');
    expect(server?.content).toContain('/api/health');
    expect(plan.verify).toContain('npm run check');
  });
});
