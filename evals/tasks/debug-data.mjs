import { packageJson, verify } from './support.mjs';

export const debugDataTasks = [
  {
    id: 'debug-dual-source',
    category: 'debug',
    title: '消除双事实源状态不同步',
    prompt: 'store.mjs 同时维护变量 value 与 config.value,getValue 读的是陈旧副本。请收敛为单一事实源,保证 setValue 后 getValue 与 getConfig().value 一致;补 repro.mjs 覆盖 0 与负数等值。',
    debugEvidence: ['repro.mjs 可跑', '写后读一致', '单一事实源'],
    files: {
      'package.json': packageJson(),
      'store.mjs': `const config = { value: 1 };
let value = 1;

export function setValue(next) {
  value = next;
}

export function getValue() {
  return config.value;
}

export function getConfig() {
  return { ...config };
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { getConfig, getValue, setValue } from './store.mjs';

test('reads what it writes', () => {
  setValue(5);
  assert.equal(getValue(), 5);
  assert.equal(getConfig().value, 5);
});
`,
    },
    reference: {
      'store.mjs': `let current = 1;

export function setValue(next) {
  current = next;
}

export function getValue() {
  return current;
}

export function getConfig() {
  return { value: current };
}
`,
      'repro.mjs': `import assert from 'node:assert/strict';
import { getConfig, getValue, setValue } from './store.mjs';

for (const value of [0, -1, 42]) {
  setValue(value);
  assert.equal(getValue(), value);
  assert.equal(getConfig().value, value);
}
console.log('repro: single source of truth');
`,
    },
    verifier: verify(`
const { getConfig, getValue, setValue } = await load('store.mjs');
for (const value of [5, 0, -1, 42]) {
  setValue(value);
  assert.equal(getValue(), value);
  assert.equal(getConfig().value, value);
}
runTests();
runRepro();
`),
  },
  {
    id: 'debug-migration-recovery',
    category: 'debug',
    title: '迁移失败可回滚',
    prompt: 'migrate 先覆盖 data.json 再可能失败,失败后原数据丢失。请改为:写入前备份 data.json.bak,抛错时从备份恢复,成功时返回备份路径;补 repro.mjs 覆盖失败回滚与成功迁移。',
    debugEvidence: ['repro.mjs 可跑', '失败回滚', '成功留备份'],
    files: {
      'package.json': packageJson(),
      'migrate.mjs': `import { join } from 'node:path';
import { writeFileSync } from 'node:fs';

export function migrate(dir, options = {}) {
  const file = join(dir, 'data.json');
  writeFileSync(file, JSON.stringify({ version: 2, items: [] }));
  if (options.failAfterWrite) throw new Error('migration failed');
  return {};
}
`,
    },
    reference: {
      'migrate.mjs': `import { copyFileSync, existsSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

export function migrate(dir, options = {}) {
  const file = join(dir, 'data.json');
  const backup = file + '.bak';
  if (existsSync(file)) copyFileSync(file, backup);
  try {
    writeFileSync(file, JSON.stringify({ version: 2, items: [] }));
    if (options.failAfterWrite) throw new Error('migration failed');
    return { backup: existsSync(backup) ? backup : null };
  } catch (error) {
    if (existsSync(backup)) copyFileSync(backup, file);
    throw error;
  }
}
`,
      'repro.mjs': `import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { migrate } from './migrate.mjs';

const dir = mkdtempSync(join(tmpdir(), 'migrate-repro-'));
const file = join(dir, 'data.json');
const original = JSON.stringify({ version: 1, items: ['keep'] });
writeFileSync(file, original);
assert.throws(() => migrate(dir, { failAfterWrite: true }), /migration failed/);
assert.equal(readFileSync(file, 'utf8'), original, 'rollback failed');
const result = migrate(dir);
assert.ok(result.backup, 'missing backup path');
console.log('repro: migration is recoverable');
`,
    },
    verifier: verify(`
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
const { migrate } = await load('migrate.mjs');
const dir = mkdtempSync(join(tmpdir(), 'migrate-check-'));
const file = join(dir, 'data.json');
const original = JSON.stringify({ version: 1, items: ['keep'] });
writeFileSync(file, original);
assert.throws(() => migrate(dir, { failAfterWrite: true }), /migration failed/);
assert.equal(readFileSync(file, 'utf8'), original, 'original data lost after failure');
const result = migrate(dir);
const migrated = JSON.parse(readFileSync(file, 'utf8'));
assert.equal(migrated.version, 2);
assert.ok(result.backup, 'backup path missing');
assert.equal(JSON.parse(readFileSync(result.backup, 'utf8')).version, 1);
runRepro();
`),
  },
  {
    id: 'debug-scope-guard',
    category: 'debug',
    title: '拦截路径越界并解释 scope',
    prompt: 'safeJoin 直接拼接路径,允许 ../ 逃出工作区。请改成:非法字符或越界(相对路径含 ..、绝对路径不在根内)抛 RangeError,合法相对路径返回根内绝对路径;补 repro.mjs 覆盖越界拒绝与合法放行。',
    debugEvidence: ['repro.mjs 可跑', '越界被拒绝', '合法路径放行'],
    files: {
      'package.json': packageJson(),
      'paths.mjs': `import { isAbsolute, join, normalize } from 'node:path';

export function safeJoin(root, rel) {
  return normalize(join(root, rel));
}
`,
    },
    reference: {
      'paths.mjs': `import { isAbsolute, relative, resolve } from 'node:path';

export function safeJoin(root, rel) {
  if (typeof rel !== 'string' || rel.includes('\\0')) {
    throw new RangeError('invalid path');
  }
  const base = resolve(root);
  const target = isAbsolute(rel) ? resolve(rel) : resolve(base, rel);
  const inside = relative(base, target);
  if (inside.startsWith('..') || isAbsolute(inside)) {
    throw new RangeError('path escapes workspace: ' + rel);
  }
  return target;
}
`,
      'repro.mjs': `import assert from 'node:assert/strict';
import { resolve } from 'node:path';
import { safeJoin } from './paths.mjs';

const root = resolve(process.cwd(), 'workspace-fixture');
assert.throws(() => safeJoin(root, '../etc/passwd'), RangeError);
assert.throws(() => safeJoin(root, 'a/../../b'), RangeError);
assert.equal(safeJoin(root, 'src/a.ts'), resolve(root, 'src/a.ts'));
console.log('repro: workspace escape blocked');
`,
    },
    verifier: verify(`
const { safeJoin } = await load('paths.mjs');
const root = resolve(workspace, 'ws');
assert.throws(() => safeJoin(root, '../etc/passwd'), RangeError, 'parent traversal must fail');
assert.throws(() => safeJoin(root, 'a/../../b'), RangeError, 'nested traversal must fail');
assert.throws(() => safeJoin(root, resolve(workspace, 'outside', 'x')), RangeError, 'absolute outside must fail');
assert.equal(safeJoin(root, 'src/a.ts'), resolve(root, 'src/a.ts'));
assert.equal(safeJoin(root, './src/b.ts'), resolve(root, 'src/b.ts'));
runRepro();
`),
  },
];
