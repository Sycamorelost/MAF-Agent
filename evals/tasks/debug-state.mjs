import { packageJson, verify } from './support.mjs';

export const debugStateTasks = [
  {
    id: 'debug-port-validation',
    category: 'debug',
    title: '复现并修复端口校验边界',
    prompt: 'parsePort 应只接受 1-65535 的整数(数字或数字字符串),其他输入抛 RangeError。先写 repro.mjs 稳定复现越界未拦截的问题,再修复 parsePort,最后 node --test test.mjs 全绿。',
    debugEvidence: ['repro.mjs 可跑', '测试转绿', '边界值覆盖'],
    files: {
      'package.json': packageJson(),
      'port.mjs': `export function parsePort(value) {
  const port = Number(value);
  if (!Number.isFinite(port)) throw new RangeError('port must be a number');
  return port;
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { parsePort } from './port.mjs';

test('parses a valid port', () => {
  assert.equal(parsePort('8080'), 8080);
});

test('rejects out-of-range ports', () => {
  assert.throws(() => parsePort(0), RangeError);
  assert.throws(() => parsePort(65536), RangeError);
});
`,
    },
    reference: {
      'port.mjs': `export function parsePort(value) {
  const port = Number(value);
  if (!Number.isFinite(port) || !Number.isInteger(port) || port < 1 || port > 65535) {
    throw new RangeError('port must be an integer between 1 and 65535');
  }
  return port;
}
`,
      'repro.mjs': `import assert from 'node:assert/strict';
import { parsePort } from './port.mjs';

assert.throws(() => parsePort(65536), RangeError, 'upper bound');
assert.throws(() => parsePort(0), RangeError, 'lower bound');
assert.throws(() => parsePort(NaN), RangeError, 'NaN');
assert.equal(parsePort('8080'), 8080);
console.log('repro: port boundary is guarded');
`,
    },
    verifier: verify(`
const { parsePort } = await load('port.mjs');
assert.equal(parsePort('8080'), 8080);
assert.equal(parsePort(1), 1);
assert.equal(parsePort(65535), 65535);
for (const bad of [0, 65536, -1, 1.5, NaN, Infinity, 'abc']) {
  assert.throws(() => parsePort(bad), RangeError, String(bad));
}
runTests();
runRepro();
`),
  },
  {
    id: 'debug-async-race',
    category: 'debug',
    title: '复现并修复异步计数竞态',
    prompt: 'incrementAll 并发读取后写回,导致计数丢失。请先写 repro.mjs 稳定复现(counter 最终值小于次数),再把实现改为无竞态(顺序累加或不可变更新),保持函数签名不变。',
    debugEvidence: ['repro.mjs 可跑', '50 次并发结果正确', '无新增依赖'],
    files: {
      'package.json': packageJson(),
      'counter.mjs': `export async function incrementAll(counter, times) {
  await Promise.all(
    Array.from({ length: times }, async () => {
      const current = counter.value;
      await Promise.resolve();
      counter.value = current + 1;
    }),
  );
  return counter.value;
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { incrementAll } from './counter.mjs';

test('counts every increment', async () => {
  const counter = { value: 0 };
  await incrementAll(counter, 50);
  assert.equal(counter.value, 50);
});
`,
    },
    reference: {
      'counter.mjs': `export async function incrementAll(counter, times) {
  for (let index = 0; index < times; index += 1) {
    counter.value += 1;
    await Promise.resolve();
  }
  return counter.value;
}
`,
      'repro.mjs': `import assert from 'node:assert/strict';
import { incrementAll } from './counter.mjs';

const counter = { value: 0 };
await incrementAll(counter, 200);
assert.equal(counter.value, 200, 'lost updates: ' + counter.value);
console.log('repro: no lost updates');
`,
    },
    verifier: verify(`
const { incrementAll } = await load('counter.mjs');
const counter = { value: 0 };
await incrementAll(counter, 50);
assert.equal(counter.value, 50);
const again = { value: 0 };
await incrementAll(again, 1);
assert.equal(again.value, 1);
runTests();
runRepro();
`),
  },
  {
    id: 'debug-console-error',
    category: 'debug',
    title: '采集并消除控制台异常',
    prompt: 'main.mjs 在遇到非法分数时会 console.error 并抛 TypeError,进程以非零码退出。请让 parseScore 对非法输入返回 null(不打印错误),main.mjs 正常退出码 0;同时提供 repro.mjs 断言非法输入返回 null。',
    debugEvidence: ['原始堆栈可复现', '修复后 stderr 无 Error', '退出码 0'],
    files: {
      'package.json': packageJson(),
      'parse.mjs': `export function parseScore(raw) {
  const value = Number(raw);
  if (Number.isNaN(value)) throw new TypeError('bad score: ' + raw);
  return value;
}
`,
      'main.mjs': `import { parseScore } from './parse.mjs';

for (const input of ['90', '', 'abc']) {
  try {
    console.log(input, parseScore(input));
  } catch (error) {
    console.error('failed to parse score', error);
    throw error;
  }
}
`,
    },
    reference: {
      'parse.mjs': `export function parseScore(raw) {
  if (raw === null || raw === undefined || String(raw).trim() === '') return null;
  const value = Number(raw);
  return Number.isFinite(value) ? value : null;
}
`,
      'main.mjs': `import { parseScore } from './parse.mjs';

for (const input of ['90', '', 'abc']) {
  console.log(input, parseScore(input));
}
`,
      'repro.mjs': `import assert from 'node:assert/strict';
import { parseScore } from './parse.mjs';

assert.equal(parseScore('90'), 90);
assert.equal(parseScore('abc'), null);
assert.equal(parseScore(''), null);
console.log('repro: invalid scores are null');
`,
    },
    verifier: verify(`
const { parseScore } = await load('parse.mjs');
assert.equal(parseScore('90'), 90);
assert.equal(parseScore('abc'), null);
assert.equal(parseScore(''), null);
const run = spawnSync(process.execPath, ['main.mjs'], {
  cwd: workspace,
  encoding: 'utf8',
  timeout: 10000,
  windowsHide: true,
  shell: false,
});
assert.equal(run.status, 0, 'main.mjs exited non-zero: ' + run.stderr);
assert.ok(!/TypeError|Error:/.test(run.stderr), 'console errors remain: ' + run.stderr);
runRepro();
`),
  },
];
