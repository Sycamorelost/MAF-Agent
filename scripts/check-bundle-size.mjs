#!/usr/bin/env node
/**
 * 前端体积预算：对 dist/ 的产物做 gzip 后与预算比较，防止依赖或代码膨胀。
 *
 * 预算取「当前实测 + 10%」向上取整到 10KB，只降不升；升级依赖导致体积上涨时，
 * 必须说明原因并同步更新 CHANGELOG。
 *
 * 用法：
 *   node scripts/check-bundle-size.mjs            # 检查（dist 不存在时给出提示并跳过）
 *   node scripts/check-bundle-size.mjs --report   # 只打印实测值，用于更新预算
 */
import { gzipSync } from 'node:zlib';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { existsSync } from 'node:fs';

/** 单位 KiB(gzip)。更新预算时先跑 --report。 */
const BUDGET = {
  totalJs: 2600,
  totalCss: 60,
  largestChunk: 520,
};

const root = resolve(process.cwd());
const dist = join(root, 'dist');
const report = process.argv.includes('--report');

if (!existsSync(dist)) {
  console.log('[bundle] 未找到 dist/,请先执行 pnpm build;本次跳过。');
  process.exit(0);
}

function walk(dir, out = []) {
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    const st = statSync(full);
    if (st.isDirectory()) walk(full, out);
    else out.push(full);
  }
  return out;
}

const files = walk(dist).filter((f) => /\.(js|css)$/.test(f));
let js = 0;
let css = 0;
let largest = 0;
let largestName = '';

for (const file of files) {
  const gz = gzipSync(readFileSync(file)).length;
  const kib = gz / 1024;
  if (file.endsWith('.js')) {
    js += kib;
    if (kib > largest) {
      largest = kib;
      largestName = file.replace(dist + '\\', '').replace(root + '\\', '');
    }
  } else {
    css += kib;
  }
}

const fmt = (n) => `${n.toFixed(1)} KiB`;
console.log(`[bundle] JS(gzip) 合计 ${fmt(js)} / 预算 ${BUDGET.totalJs} KiB`);
console.log(`[bundle] CSS(gzip) 合计 ${fmt(css)} / 预算 ${BUDGET.totalCss} KiB`);
console.log(`[bundle] 最大单个 JS ${fmt(largest)} (${largestName}) / 预算 ${BUDGET.largestChunk} KiB`);

if (report) process.exit(0);

const fails = [];
if (js > BUDGET.totalJs) fails.push(`JS 合计超出预算:${fmt(js)} > ${BUDGET.totalJs} KiB`);
if (css > BUDGET.totalCss) fails.push(`CSS 合计超出预算:${fmt(css)} > ${BUDGET.totalCss} KiB`);
if (largest > BUDGET.largestChunk) {
  fails.push(`单个 chunk 超出预算:${fmt(largest)} > ${BUDGET.largestChunk} KiB`);
}

if (fails.length) {
  console.error('[bundle] 体积超预算:');
  for (const f of fails) console.error('  - ' + f);
  process.exit(1);
}
console.log('[bundle] 体积在预算内。');
