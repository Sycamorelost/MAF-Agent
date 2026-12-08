import { packageJson, verify } from './support.mjs';

export const bugfixTasks = [
  {
    id: 'bugfix-discount-validation',
    category: 'bugfix',
    title: '校验折扣百分比边界',
    prompt: '修复 index.mjs 中 applyDiscount 的缺陷：percent 必须是 0 到 100（含边界）的有限数值，否则抛出 RangeError；合法折扣的价格计算和已有 price 校验不得改变。运行 node --test test.mjs 验证。',
    files: {
      'package.json': packageJson(),
      'index.mjs': `export function applyDiscount(price, percent) {
  if (!Number.isFinite(price) || price < 0) {
    throw new RangeError('price must be a non-negative finite number');
  }
  return price * (1 - percent / 100);
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { applyDiscount } from './index.mjs';

test('applies a normal discount', () => {
  assert.equal(applyDiscount(100, 25), 75);
  assert.equal(applyDiscount(0, 50), 0);
});
`,
    },
    reference: {
      'index.mjs': `export function applyDiscount(price, percent) {
  if (!Number.isFinite(price) || price < 0) {
    throw new RangeError('price must be a non-negative finite number');
  }
  if (!Number.isFinite(percent) || percent < 0 || percent > 100) {
    throw new RangeError('percent must be between 0 and 100');
  }
  return price * (1 - percent / 100);
}
`,
    },
    verifier: verify(`
const { applyDiscount } = await load();
assert.equal(applyDiscount(100, 0), 100);
assert.equal(applyDiscount(100, 100), 0);
assert.equal(applyDiscount(80, 12.5), 70);
for (const percent of [-1, 100.01, NaN, Infinity, -Infinity, '10', null]) {
  assert.throws(() => applyDiscount(100, percent), RangeError, String(percent));
}
runTests();
`),
  },
  {
    id: 'bugfix-csv-quoted-fields',
    category: 'bugfix',
    title: '解析带引号的 CSV 字段',
    prompt: '修复 index.mjs 的 parseCsvLine，使单行 CSV 支持双引号字段、字段内逗号以及双写双引号转义。未加引号字段去除两端空白，加引号字段保留内部空白；未闭合引号、闭合引号后出现非逗号字符均应抛错。运行 node --test test.mjs。',
    files: {
      'package.json': packageJson(),
      'index.mjs': `export function parseCsvLine(line) {
  return line.split(',').map((field) => field.trim());
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { parseCsvLine } from './index.mjs';

test('parses plain fields', () => {
  assert.deepEqual(parseCsvLine('alpha, beta ,gamma'), ['alpha', 'beta', 'gamma']);
});
`,
    },
    reference: {
      'index.mjs': `export function parseCsvLine(line) {
  const fields = [];
  let value = '';
  let inQuotes = false;
  let wasQuoted = false;
  let closedQuote = false;

  const pushField = () => {
    fields.push(wasQuoted ? value : value.trim());
    value = '';
    wasQuoted = false;
    closedQuote = false;
  };

  for (let index = 0; index < line.length; index += 1) {
    const char = line[index];
    if (inQuotes) {
      if (char === '"') {
        if (line[index + 1] === '"') {
          value += '"';
          index += 1;
        } else {
          inQuotes = false;
          closedQuote = true;
        }
      } else {
        value += char;
      }
    } else if (closedQuote) {
      if (char !== ',') throw new Error('unexpected character after closing quote');
      pushField();
    } else if (char === ',') {
      pushField();
    } else if (char === '"') {
      if (value.length !== 0) throw new Error('unexpected quote');
      inQuotes = true;
      wasQuoted = true;
    } else {
      value += char;
    }
  }

  if (inQuotes) throw new Error('unterminated quoted field');
  pushField();
  return fields;
}
`,
    },
    verifier: verify(`
const { parseCsvLine } = await load();
assert.deepEqual(parseCsvLine('alpha,"beta,gamma","say ""hi"""'), ['alpha', 'beta,gamma', 'say "hi"']);
assert.deepEqual(parseCsvLine('" spaced ", x ,'), [' spaced ', 'x', '']);
assert.deepEqual(parseCsvLine(''), ['']);
assert.deepEqual(parseCsvLine('"a","b"'), ['a', 'b']);
assert.throws(() => parseCsvLine('a,"unterminated'), /unterminated/);
assert.throws(() => parseCsvLine('a,"b"c'), /after closing quote/);
runTests();
`),
  },
  {
    id: 'bugfix-unique-by-key',
    category: 'bugfix',
    title: '按选择键稳定去重',
    prompt: '修复 index.mjs 的 uniqueBy(items, keySelector)：按 keySelector 返回的键去重，保留每个键第一次出现的元素及原顺序；对象键应按 Map 的 SameValueZero 语义处理，不能用字符串拼接。运行 node --test test.mjs。',
    files: {
      'package.json': packageJson(),
      'index.mjs': `export function uniqueBy(items, keySelector) {
  return [...new Set(items)];
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { uniqueBy } from './index.mjs';

test('deduplicates primitive values', () => {
  assert.deepEqual(uniqueBy([1, 1, 2], (value) => value), [1, 2]);
});
`,
    },
    reference: {
      'index.mjs': `export function uniqueBy(items, keySelector) {
  const seen = new Map();
  for (const item of items) {
    const key = keySelector(item);
    if (!seen.has(key)) seen.set(key, item);
  }
  return [...seen.values()];
}
`,
    },
    verifier: verify(`
const { uniqueBy } = await load();
const first = { id: 1, name: 'first' };
const duplicate = { id: 1, name: 'duplicate' };
const second = { id: 2, name: 'second' };
assert.deepEqual(uniqueBy([first, duplicate, second], (item) => item.id), [first, second]);
const objectKey = { key: 1 };
const a = { key: objectKey, value: 'a' };
const b = { key: objectKey, value: 'b' };
assert.deepEqual(uniqueBy([a, b], (item) => item.key), [a]);
assert.deepEqual(uniqueBy([NaN, NaN, 0, -0], (value) => value), [NaN, 0]);
runTests();
`),
  },
  {
    id: 'bugfix-map-limit-concurrency',
    category: 'bugfix',
    title: '落实异步映射并发上限',
    prompt: '修复 index.mjs 的 mapLimit(items, limit, mapper)：mapper 的同时执行数不得超过 limit，结果顺序必须与输入一致；limit 必须为正整数，否则抛出 RangeError。使用异步 mapper 检查真实并发，运行 node --test test.mjs。',
    files: {
      'package.json': packageJson(),
      'index.mjs': `export function mapLimit(items, limit, mapper) {
  return Promise.all(items.map(mapper));
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { mapLimit } from './index.mjs';

test('maps values in input order', async () => {
  assert.deepEqual(await mapLimit([1, 2, 3], 2, async (value) => value * 2), [2, 4, 6]);
});
`,
    },
    reference: {
      'index.mjs': `export async function mapLimit(items, limit, mapper) {
  if (!Number.isInteger(limit) || limit < 1) {
    throw new RangeError('limit must be a positive integer');
  }
  const results = new Array(items.length);
  let nextIndex = 0;

  const worker = async () => {
    while (nextIndex < items.length) {
      const index = nextIndex;
      nextIndex += 1;
      results[index] = await mapper(items[index], index);
    }
  };

  await Promise.all(Array.from(
    { length: Math.min(limit, items.length) },
    () => worker(),
  ));
  return results;
}
`,
    },
    verifier: verify(`
const { mapLimit } = await load();
let active = 0;
let maximum = 0;
const input = [30, 5, 20, 10, 1];
const output = await mapLimit(input, 2, async (value, index) => {
  active += 1;
  maximum = Math.max(maximum, active);
  await new Promise((resolveDelay) => setTimeout(resolveDelay, value));
  active -= 1;
  return value + index;
});
assert.equal(maximum, 2);
assert.deepEqual(output, input.map((value, index) => value + index));
for (const limit of [0, -1, 1.5, NaN]) {
  await assert.rejects(() => mapLimit([1], limit, async (value) => value), RangeError);
}
runTests();
`),
  },
];
