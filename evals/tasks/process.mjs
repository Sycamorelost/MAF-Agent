import { packageJson, verify } from './support.mjs';

/**
 * 过程断言任务(A3):除了「结果对不对」,还要求过程符合预算。
 *
 * 断言在 harness 侧执行(见 evals/lib/assertions.mjs),数据来自 runner 写入的
 * EVAL_RESULT_PATH:steps(工具轮次)/ ranTests(是否真的跑过测试)。
 * self-test 只验证「原始失败、参考通过」,不评估过程断言。
 */
export const processTasks = [
  {
    id: 'process-slugify-with-tests',
    category: 'test',
    title: '修好 slugify 且必须真的跑测试',
    prompt:
      'index.mjs 的 slugify 未去掉标点,已有 test.mjs 会失败。请让 slugify 把非字母数字字符折叠成单个连字符、去掉首尾连字符,并真正执行 node --test test.mjs 确认通过(过程会被检查:是否跑过测试、工具轮次是否超限)。',
    expect: { maxSteps: 10, ranTests: true },
    files: {
      'package.json': packageJson(),
      'index.mjs': `export function slugify(input) {
  return String(input).toLowerCase().replace(/\\s+/g, '-');
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { slugify } from './index.mjs';

test('slugify folds punctuation into hyphens', () => {
  assert.equal(slugify('Hello, World!'), 'hello-world');
  assert.equal(slugify('  Rust & Tauri  '), 'rust-tauri');
});
`,
    },
    reference: {
      'index.mjs': `export function slugify(input) {
  return String(input)
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
}
`,
    },
    verifier: verify(`
const { slugify } = await load();
assert.equal(slugify('Hello, World!'), 'hello-world');
assert.equal(slugify('  Rust & Tauri  '), 'rust-tauri');
assert.equal(slugify('already-slug'), 'already-slug');
runTests();
`),
  },
  {
    id: 'process-config-parse-budget',
    category: 'debug',
    title: '按预算修好配置解析并留复现脚本',
    prompt:
      'repro.mjs 能复现 index.mjs 里 parseConfig 的缺陷:值为空串、含注释行、键重复时结果都不对。请修好 parseConfig(空值保留空串、忽略 # 开头行、后者覆盖前者),保持 repro.mjs 可跑通,并控制工具轮次不超过 10。',
    expect: { maxSteps: 10, ranTests: false },
    debugEvidence: ['repro.mjs 可跑', '重复键后者覆盖', '注释行被忽略'],
    files: {
      'package.json': packageJson(),
      'index.mjs': `export function parseConfig(text) {
  const out = {};
  for (const line of text.split('\\n')) {
    const [key, value] = line.split('=');
    out[key.trim()] = (value ?? '').trim();
  }
  return out;
}
`,
      'repro.mjs': `import { parseConfig } from './index.mjs';

const parsed = parseConfig('# comment\\nhost=localhost\\nport=\\nport=8080');
if (parsed['# comment'] !== undefined) throw new Error('comment line leaked into config');
if (parsed.port !== '8080') throw new Error('last key should win: ' + parsed.port);
if (parsed.host !== 'localhost') throw new Error('host lost: ' + parsed.host);
`,
    },
    reference: {
      'index.mjs': `export function parseConfig(text) {
  const out = {};
  for (const raw of text.split('\\n')) {
    const line = raw.trim();
    if (!line || line.startsWith('#')) continue;
    const index = line.indexOf('=');
    if (index < 0) continue;
    out[line.slice(0, index).trim()] = line.slice(index + 1).trim();
  }
  return out;
}
`,
    },
    verifier: verify(`
runRepro();
const { parseConfig } = await load();
assert.deepEqual(parseConfig('a=1\\nb=2'), { a: '1', b: '2' });
assert.deepEqual(parseConfig('# c\\nx=\\nx=9'), { x: '9' });
assert.deepEqual(parseConfig('\\n  k = v  \\n'), { k: 'v' });
`),
  },
];
