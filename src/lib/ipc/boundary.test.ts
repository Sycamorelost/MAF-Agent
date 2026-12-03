import { describe, expect, it } from 'vitest';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';

/**
 * IPC 边界守卫:生产代码只能在 `src/lib/ipc/` 下引入 `invoke`。
 *
 * 组件 / store / 业务 lib 直接 invoke 会让命令名、参数命名(camelCase ↔ snake_case)
 * 和错误处理散落各处,历史上已经出现同一命令多处拼装的情况。
 * 测试文件允许 mock 模块;非 Tauri 环境(网页预览)不得引入该模块。
 */
const SRC = join(process.cwd(), 'src');
const IPC_DIR = join(SRC, 'lib', 'ipc');

function walk(dir: string, out: string[] = []): string[] {
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) walk(full, out);
    else if (/\.(ts|tsx)$/.test(name)) out.push(full);
  }
  return out;
}

describe('IPC 边界', () => {
  it('生产代码不直接 import @tauri-apps/api/core', () => {
    const offenders = walk(SRC)
      .filter((full) => !full.startsWith(IPC_DIR + sep))
      .filter((full) => !/\.test\.(ts|tsx)$/.test(full))
      .filter((full) => readFileSync(full, 'utf8').includes('@tauri-apps/api/core'))
      .map((full) => relative(SRC, full).replace(/\\/g, '/'));
    expect(offenders.sort()).toEqual([]);
  });
});
