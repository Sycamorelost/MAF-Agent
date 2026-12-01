#!/usr/bin/env node
/**
 * 从约定式提交生成发布说明(P2-2)：读取上一个版本 tag 到 HEAD 的提交，
 * 按 Conventional Commits 的类型分组，输出可直接粘进 CHANGELOG 的片段。
 *
 * 用法：
 *   node scripts/release-notes.mjs              # 自上一个 tag 起
 *   node scripts/release-notes.mjs --from=v2.11.0
 *   node scripts/release-notes.mjs --out=notes.md
 */
import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';

const args = process.argv.slice(2);
const fromArg = args.find((a) => a.startsWith('--from='));
const outArg = args.find((a) => a.startsWith('--out='));

function git(gitArgs) {
  try {
    return execFileSync('git', gitArgs, { encoding: 'utf8' }).trim();
  } catch {
    return '';
  }
}

const lastTag = fromArg ? fromArg.slice('--from='.length) : git(['describe', '--tags', '--abbrev=0']);
const range = lastTag ? `${lastTag}..HEAD` : 'HEAD';
const log = git(['log', range, '--no-merges', '--format=%h%x09%s']);

const GROUPS = [
  ['feat', '新增'],
  ['fix', '修复'],
  ['perf', '性能'],
  ['refactor', '重构'],
  ['docs', '文档'],
  ['test', '测试'],
  ['build', '构建'],
  ['ci', '持续集成'],
  ['style', '样式'],
  ['chore', '杂项'],
  ['revert', '回滚'],
];

const buckets = new Map(GROUPS.map(([k]) => [k, []]));
const conventional = /^(\w+)(?:\(([^)]*)\))?(!)?:\s*(.+)$/;

for (const line of log.split('\n').filter(Boolean)) {
  const [hash, subject] = line.split('\t');
  const m = subject.match(conventional);
  if (!m) {
    buckets.get('chore').push(`- ${subject} (${hash})`);
    continue;
  }
  const [, type, scope, bang, text] = m;
  const breaking = bang ? '**[破坏性]** ' : '';
  const label = scope ? `${text}（${scope}）` : text;
  const bucket = buckets.has(type) ? type : 'chore';
  buckets.get(bucket).push(`- ${breaking}${label} (${hash})`);
}

const lines = [];
lines.push(`## [Unreleased]${lastTag ? `（自 ${lastTag}）` : ''}`);
lines.push('');
let total = 0;
for (const [key, title] of GROUPS) {
  const items = buckets.get(key);
  if (!items.length) continue;
  total += items.length;
  lines.push(`### ${title}`);
  lines.push('');
  lines.push(...items);
  lines.push('');
}
if (total === 0) lines.push('本区间没有可记录的提交。');

const text = lines.join('\n');
if (outArg) {
  writeFileSync(outArg.slice('--out='.length), text, 'utf8');
  console.log(`[notes] 已写入 ${outArg.slice('--out='.length)}（${total} 条）`);
} else {
  console.log(text);
}
