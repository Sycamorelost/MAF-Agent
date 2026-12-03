//! 包管理器命令构造的冻结测试:pnpm/yarn 走 corepack,其他管理器不包壳。

import { describe, expect, it } from 'vitest';
import { managerBin, runScriptCommand } from './commands';

describe('managerBin', () => {
  it('pnpm / yarn 走 corepack(未全局安装时也能跑)', () => {
    expect(managerBin('pnpm')).toBe('corepack pnpm');
    expect(managerBin('yarn')).toBe('corepack yarn');
  });

  it('npm / bun 不额外包一层', () => {
    expect(managerBin('npm')).toBe('npm');
    expect(managerBin('bun')).toBe('bun');
  });
});

describe('runScriptCommand', () => {
  it('拼出可执行脚本命令', () => {
    expect(runScriptCommand('pnpm', 'lint')).toBe('corepack pnpm run lint');
    expect(runScriptCommand('npm', 'test')).toBe('npm run test');
  });
});
