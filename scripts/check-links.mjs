#!/usr/bin/env node
/**
 * 文档坏链检查：校验 Markdown 里的相对链接、图片路径，以及代码/样式里出现的 docs/*.md 引用。
 *
 * 只检查「文件是否存在」，不校验 #锚点（GitHub 的中文标题锚点规则与本地渲染器不一致，
 * 误报成本高于收益）。外部 http(s) 链接不在本脚本职责内。
 */
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, resolve, sep } from 'node:path';
import { existsSync } from 'node:fs';

const ROOT = resolve(process.cwd());
const SCAN_DIRS = ['src', 'src-tauri/src'];

function walk(dir, out = []) {
  if (!existsSync(dir)) return out;
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    const st = statSync(full);
    if (st.isDirectory()) walk(full, out);
    else out.push(full);
  }
  return out;
}

function collectMarkdown() {
  const files = [];
  for (const rel of ['README.md', 'CHANGELOG.md', 'CONTRIBUTING.md', 'SECURITY.md']) {
    const full = join(ROOT, rel);
    if (existsSync(full)) files.push(full);
  }
  for (const full of walk(join(ROOT, 'docs'))) {
    if (full.endsWith('.md')) files.push(full);
  }
  return files;
}

const problems = [];

/** 校验一个相对目标（去掉锚点与查询串）是否存在。 */
function checkTarget(fromFile, target, kind) {
  if (!target) return;
  if (/^(https?:|mailto:|tel:|data:|ipc:|#$)/i.test(target)) return;
  const clean = target.split('#')[0].split('?')[0].trim();
  if (!clean) return;
  let decoded = clean;
  try {
    decoded = decodeURI(clean);
  } catch {
    /* 保留原样,按字面路径检查 */
  }
  const abs = decoded.startsWith('/') ? join(ROOT, decoded) : resolve(dirname(fromFile), decoded);
  if (!existsSync(abs)) {
    problems.push(`${rel(fromFile)}: ${kind} 指向不存在的路径 -> ${target}`);
  }
}

function rel(p) {
  return p.replace(ROOT + sep, '').replace(/\\/g, '/');
}

const mdLink = /!?\[[^\]]*\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g;
const htmlSrc = /<(?:img|a)\s[^>]*(?:src|href)="([^"]+)"/g;

for (const file of collectMarkdown()) {
  const text = readFileSync(file, 'utf8');
  for (const m of text.matchAll(mdLink)) checkTarget(file, m[1], '链接');
  for (const m of text.matchAll(htmlSrc)) checkTarget(file, m[1], 'HTML 引用');
}

// 代码与样式里对 docs/*.md 的引用（历史上出现过悬空引用）
const docsRef = /(?:\.\.?\/)*(docs\/[A-Za-z0-9_\-\u4e00-\u9fa5/]+\.md)/g;
for (const dir of SCAN_DIRS) {
  for (const file of walk(join(ROOT, dir))) {
    if (!/\.(ts|tsx|css|rs|json|md)$/.test(file)) continue;
    // 测试夹具里的路径字符串不算文档引用
    if (/\.test\.(ts|tsx)$/.test(file) || /(^|[\\/])tests?\.rs$/.test(file) || /_tests\.rs$/.test(file)) {
      continue;
    }
    const text = readFileSync(file, 'utf8');
    for (const m of text.matchAll(docsRef)) {
      if (!existsSync(join(ROOT, m[1]))) {
        problems.push(`${rel(file)}: 引用了不存在的文档 -> ${m[1]}`);
      }
    }
  }
}

if (problems.length) {
  console.error(`[links] 发现 ${problems.length} 处坏链/悬空引用:`);
  for (const p of problems) console.error('  - ' + p);
  process.exit(1);
}
console.log(`[links] 检查了 ${collectMarkdown().length} 篇文档与代码引用,未发现坏链。`);
