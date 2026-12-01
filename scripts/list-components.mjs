#!/usr/bin/env node
/**
 * 生成轻量组件文档(P2-1)：扫描 src/components，提取每个组件的导出名与 JSDoc 首行，
 * 写成 docs/reference/components.md。不引入 Storybook：本项目的组件都是应用内私有组件，
 * 需要的是「有哪些、各自管什么、在哪个文件」，而不是可交互的独立演示站。
 *
 * 用法：node scripts/list-components.mjs
 */
import { readdirSync, readFileSync, statSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join, resolve, relative } from 'node:path';

const root = resolve(process.cwd());
const compDir = join(root, 'src/components');
const outFile = join(root, 'docs/reference/components.md');

function walk(dir, out = []) {
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) walk(full, out);
    else if (full.endsWith('.tsx') && !full.endsWith('.test.tsx')) out.push(full);
  }
  return out;
}

/** 取导出语句前最近的 JSDoc；没有 JSDoc 时退回文件顶部第一行注释作为职责说明。 */
function describe(lines, exportLine) {
  // 1) 向上找最近的「顶格」JSDoc（缩进的 JSDoc 多半是 props 注释，不能当组件职责）
  for (let i = exportLine - 1; i >= 0 && i > exportLine - 40; i--) {
    if (!lines[i].includes('*/')) continue;
    let start = -1;
    for (let j = i; j >= 0 && j > i - 30; j--) {
      if (lines[j].startsWith('/**')) {
        start = j;
        break;
      }
    }
    if (start < 0) continue;
    const first = lines
      .slice(start, i + 1)
      .join('\n')
      .replace(/\/\*\*/g, '')
      .replace(/\*\//g, '')
      .split('\n')
      .map((s) => s.replace(/^\s*\*\s?/, '').trim())
      .filter(Boolean)[0];
    return first ? first.slice(0, 90) : '';
  }
  // 2) 退回文件顶部注释（本项目部分组件用 //! 写说明）
  for (let i = 0; i < exportLine; i++) {
    const m = lines[i].match(/^\s*(?:\/\/!|\/\/)\s*(.+)$/);
    if (m) return m[1].trim().slice(0, 90);
  }
  return '';
}

const rows = [];
for (const file of walk(compDir)) {
  const lines = readFileSync(file, 'utf8').split(/\r?\n/);
  const idx = lines.findIndex((l) => /^export default function \w+/.test(l) || /^export function \w+/.test(l));
  if (idx < 0) continue;
  const name = (lines[idx].match(/^export (?:default )?function (\w+)/) || [])[1];
  const rel = relative(root, file).replace(/\\/g, '/');
  rows.push({ dir: relative(compDir, dirname(file)).replace(/\\/g, '/') || '.', name, rel, desc: describe(lines, idx) });
}

rows.sort((a, b) => (a.dir === b.dir ? a.name.localeCompare(b.name) : a.dir.localeCompare(b.dir)));

const lines = [
  '# 参考：组件清单',
  '',
  '> 归属：参考 | 负责人：@Sycamorelost | 复审日期：2027-05-31 | 由 `node scripts/list-components.mjs` 生成',
  '',
  '本文件是**索引**，不是 API 手册：列出组件的导出名、所在文件与一句话职责。props 以源码类型标注为准。',
  '改动组件后重新执行生成脚本，避免手写清单过期。',
  '',
  `共 ${rows.length} 个组件。`,
  '',
  '| 目录 | 组件 | 文件 | 职责 |',
  '|---|---|---|---|',
  ...rows.map((r) => `| ${r.dir} | \`${r.name}\` | [${r.rel.split('/').pop()}](${r.rel.replace(/^/, '../../')}) | ${r.desc || '—'} |`),
  '',
];

mkdirSync(dirname(outFile), { recursive: true });
writeFileSync(outFile, lines.join('\n'), 'utf8');
console.log(`[components] 已写入 ${relative(root, outFile)}（${rows.length} 个组件）`);
