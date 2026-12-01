#!/usr/bin/env node
/**
 * 只检查「本次改动」的前端文件是否符合 Prettier 格式。
 *
 * 为什么不做全仓检查：存量 200+ 文件采用紧凑 CSS 与手工换行，一次性格式化会产生
 * 淹没真实改动的巨型 diff（见 docs/adr/0001-adopt-quality-gates.md 的备选方案）。
 * 因此约定：新改动必须符合格式，存量在改动到时逐步格式化。
 *
 * 用法：
 *   node scripts/format-check.mjs                 # 检查工作区改动(含未跟踪)
 *   node scripts/format-check.mjs --write         # 直接格式化这些文件
 *   node scripts/format-check.mjs --base=origin/main  # 追加检查与基线分支的差异(CI 用)
 */
import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { extname, resolve } from 'node:path';

const args = process.argv.slice(2);
const write = args.includes('--write');
const baseArg = args.find((a) => a.startsWith('--base='));
const exts = new Set(['.ts', '.tsx', '.css']);

function git(gitArgs) {
  return execFileSync('git', gitArgs, { encoding: 'utf8' });
}

function list(gitArgs) {
  try {
    return git(gitArgs)
      .split(/\r?\n/)
      .map((s) => s.trim())
      .filter(Boolean);
  } catch {
    return [];
  }
}

const files = new Set();

for (const line of list(['status', '--porcelain'])) {
  // 形如 " M src/a.ts" / "?? src/b.ts" / "R  old -> new"
  const raw = line.slice(3).trim().replace(/^"|"$/g, '');
  const path = raw.includes(' -> ') ? raw.split(' -> ')[1] : raw;
  files.add(path);
}

if (baseArg) {
  const base = baseArg.slice('--base='.length);
  for (const p of list(['diff', '--name-only', `${base}...HEAD`])) files.add(p);
}

const targets = [...files].filter(
  (p) => p.startsWith('src/') && exts.has(extname(p)) && existsSync(resolve(p)),
);

if (targets.length === 0) {
  console.log('[format] 本次没有改动的前端文件,跳过。');
  process.exit(0);
}

const bin = resolve('node_modules/prettier/bin/prettier.cjs');
if (!existsSync(bin)) {
  console.error('[format] 未找到 prettier,请先执行 pnpm install。');
  process.exit(1);
}

console.log(`[format] ${write ? '格式化' : '检查'} ${targets.length} 个改动文件`);
try {
  execFileSync(process.execPath, [bin, write ? '--write' : '--check', ...targets], { stdio: 'inherit' });
} catch {
  process.exit(1);
}
