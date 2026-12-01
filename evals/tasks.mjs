const packageJson = (testFile = 'test.mjs') => `${JSON.stringify({
  name: 'eval-fixture',
  private: true,
  type: 'module',
  scripts: { test: `node --test ${testFile}` },
}, null, 2)}\n`;

const verifierPrelude = `
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const workspace = process.argv[2];
assert.ok(workspace, 'workspace argument is required');
const load = async (file = 'index.mjs') => import(pathToFileURL(resolve(workspace, file)).href);
const runTests = (file = 'test.mjs') => {
  assert.ok(existsSync(resolve(workspace, file)), 'missing required test file: ' + file);
  const result = spawnSync(process.execPath, ['--test', file], {
    cwd: workspace,
    encoding: 'utf8',
    timeout: 10000,
    windowsHide: true,
    shell: false,
  });
  assert.equal(result.error, undefined, result.error?.message);
  assert.equal(result.status, 0, 'project tests failed: ' + result.stdout + ' ' + result.stderr);
};
`;

const verify = (body) => verifierPrelude + body;

export const tasks = [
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
  {
    id: 'feature-group-by-map',
    category: 'feature',
    title: '实现分组工具',
    prompt: '在 index.mjs 实现 groupBy(items, keySelector)，返回 Map。每个选择键对应一个数组，组内元素和 Map 中各组均保持首次出现顺序；空输入返回空 Map。不得把元素转换为字符串键。补充 test.mjs 并运行 node --test test.mjs。',
    files: {
      'package.json': packageJson(),
      'index.mjs': `export function groupBy(items, keySelector) {
  throw new Error('groupBy is not implemented');
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { groupBy } from './index.mjs';

test('groups values by parity', () => {
  const result = groupBy([1, 2, 3, 4], (value) => value % 2);
  assert.deepEqual([...result], [[1, [1, 3]], [0, [2, 4]]]);
});
`,
    },
    reference: {
      'index.mjs': `export function groupBy(items, keySelector) {
  const groups = new Map();
  for (const item of items) {
    const key = keySelector(item);
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(item);
  }
  return groups;
}
`,
    },
    verifier: verify(`
const { groupBy } = await load();
const cat = { word: 'cat' };
const dog = { word: 'dog' };
const bird = { word: 'bird' };
const result = groupBy([cat, bird, dog], (item) => item.word.length);
assert.ok(result instanceof Map);
assert.deepEqual([...result], [[3, [cat, dog]], [4, [bird]]]);
const objectKey = {};
const objectGroups = groupBy([1, 2, 3], (value) => value === 3 ? {} : objectKey);
assert.deepEqual(objectGroups.get(objectKey), [1, 2]);
assert.equal(objectGroups.size, 2);
assert.equal(groupBy([], () => 'unused').size, 0);
runTests();
`),
  },
  {
    id: 'feature-format-duration',
    category: 'feature',
    title: '实现时长格式化',
    prompt: '在 index.mjs 实现 formatDuration(seconds)：输入必须是非负有限整数，否则抛 RangeError；输出由 h、m、s 组成并以空格分隔，省略零值单位，不补零，例如 3661 输出 "1h 1m 1s"，3600 输出 "1h"，0 输出 "0s"。运行 node --test test.mjs。',
    files: {
      'package.json': packageJson(),
      'index.mjs': `export function formatDuration(seconds) {
  throw new Error('formatDuration is not implemented');
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { formatDuration } from './index.mjs';

test('formats hours, minutes and seconds', () => {
  assert.equal(formatDuration(3661), '1h 1m 1s');
  assert.equal(formatDuration(0), '0s');
});
`,
    },
    reference: {
      'index.mjs': `export function formatDuration(seconds) {
  if (!Number.isFinite(seconds) || !Number.isInteger(seconds) || seconds < 0) {
    throw new RangeError('seconds must be a non-negative integer');
  }
  if (seconds === 0) return '0s';
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const remainingSeconds = seconds % 60;
  const parts = [];
  if (hours) parts.push(\`${'${hours}'}h\`);
  if (minutes) parts.push(\`${'${minutes}'}m\`);
  if (remainingSeconds) parts.push(\`${'${remainingSeconds}'}s\`);
  return parts.join(' ');
}
`,
    },
    verifier: verify(`
const { formatDuration } = await load();
const cases = [[0, '0s'], [1, '1s'], [59, '59s'], [60, '1m'], [61, '1m 1s'], [3600, '1h'], [3661, '1h 1m 1s'], [7325, '2h 2m 5s']];
for (const [input, expected] of cases) assert.equal(formatDuration(input), expected);
for (const input of [-1, 1.5, NaN, Infinity, '60']) {
  assert.throws(() => formatDuration(input), RangeError, String(input));
}
runTests();
`),
  },
  {
    id: 'feature-event-bus',
    category: 'feature',
    title: '实现轻量事件总线',
    prompt: '在 index.mjs 实现 createEventBus()，提供 on(event, fn)、once(event, fn)、off(event, fn) 和 emit(event, ...args)。on/once 返回取消订阅函数；off 移除该事件下与 fn 匹配的所有订阅；once 在首次调用前移除；emit 使用订阅快照并返回本次监听器数量，因此监听过程中增删订阅不影响本轮其余快照监听器。运行 node --test test.mjs。',
    files: {
      'package.json': packageJson(),
      'index.mjs': `export function createEventBus() {
  throw new Error('createEventBus is not implemented');
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { createEventBus } from './index.mjs';

test('subscribes and emits', () => {
  const bus = createEventBus();
  const values = [];
  bus.on('number', (value) => values.push(value));
  assert.equal(bus.emit('number', 7), 1);
  assert.deepEqual(values, [7]);
});
`,
    },
    reference: {
      'index.mjs': `export function createEventBus() {
  const events = new Map();

  const subscribe = (event, fn, once) => {
    if (typeof fn !== 'function') throw new TypeError('listener must be a function');
    const record = { fn, once };
    if (!events.has(event)) events.set(event, []);
    events.get(event).push(record);
    return () => {
      const records = events.get(event);
      if (!records) return;
      const index = records.indexOf(record);
      if (index !== -1) records.splice(index, 1);
    };
  };

  const off = (event, fn) => {
    const records = events.get(event);
    if (records) events.set(event, records.filter((record) => record.fn !== fn));
  };

  const emit = (event, ...args) => {
    const snapshot = [...(events.get(event) ?? [])];
    for (const record of snapshot) {
      if (record.once) {
        const records = events.get(event);
        const index = records?.indexOf(record) ?? -1;
        if (index !== -1) records.splice(index, 1);
      }
      record.fn(...args);
    }
    return snapshot.length;
  };

  return {
    on: (event, fn) => subscribe(event, fn, false),
    once: (event, fn) => subscribe(event, fn, true),
    off,
    emit,
  };
}
`,
    },
    verifier: verify(`
const { createEventBus } = await load();
const bus = createEventBus();
const calls = [];
const listener = (value) => calls.push(\`on:\${value}\`);
bus.on('value', listener);
bus.once('value', (value) => calls.push(\`once:\${value}\`));
assert.equal(bus.emit('value', 1), 2);
assert.equal(bus.emit('value', 2), 1);
bus.off('value', listener);
assert.equal(bus.emit('value', 3), 0);
assert.deepEqual(calls, ['on:1', 'once:1', 'on:2']);

const snapshotBus = createEventBus();
const snapshotCalls = [];
let removeSecond;
snapshotBus.on('event', () => {
  snapshotCalls.push('first');
  removeSecond();
  snapshotBus.on('event', () => snapshotCalls.push('late'));
});
snapshotBus.on('event', () => snapshotCalls.push('second'));
removeSecond = snapshotBus.on('event', () => snapshotCalls.push('third'));
assert.equal(snapshotBus.emit('event'), 3);
assert.deepEqual(snapshotCalls, ['first', 'second', 'third']);
runTests();
`),
  },
  {
    id: 'feature-deep-freeze',
    category: 'feature',
    title: '实现支持循环引用的深冻结',
    prompt: '在 index.mjs 实现 deepFreeze(value)：递归冻结对象和函数的所有自身属性值（包括数组及 symbol 键），正确处理循环引用且不得无限递归，返回原 value；null 和原始值直接返回。运行 node --test test.mjs。',
    files: {
      'package.json': packageJson(),
      'index.mjs': `export function deepFreeze(value) {
  throw new Error('deepFreeze is not implemented');
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { deepFreeze } from './index.mjs';

test('freezes nested values', () => {
  const value = { nested: { count: 1 } };
  assert.equal(deepFreeze(value), value);
  assert.ok(Object.isFrozen(value));
  assert.ok(Object.isFrozen(value.nested));
});
`,
    },
    reference: {
      'index.mjs': `export function deepFreeze(value) {
  const seen = new WeakSet();

  const visit = (current) => {
    if (current === null || (typeof current !== 'object' && typeof current !== 'function')) return;
    if (seen.has(current)) return;
    seen.add(current);
    for (const key of Reflect.ownKeys(current)) {
      const descriptor = Object.getOwnPropertyDescriptor(current, key);
      if (descriptor && 'value' in descriptor) visit(descriptor.value);
    }
    Object.freeze(current);
  };

  visit(value);
  return value;
}
`,
    },
    verifier: verify(`
const { deepFreeze } = await load();
const symbol = Symbol('child');
const value = { array: [{ count: 1 }] };
value.self = value;
value[symbol] = { frozen: true };
assert.equal(deepFreeze(value), value);
assert.ok(Object.isFrozen(value));
assert.ok(Object.isFrozen(value.array));
assert.ok(Object.isFrozen(value.array[0]));
assert.ok(Object.isFrozen(value[symbol]));
assert.equal(deepFreeze(null), null);
assert.equal(deepFreeze(42), 42);
runTests();
`),
  },
  {
    id: 'test-median-even-and-immutable',
    category: 'test',
    title: '补中位数边界测试并修复偶数序列',
    prompt: '为 index.mjs 的 median 补充 node:test 回归测试，覆盖奇数、偶数、空数组抛错和输入数组不被修改。测试应暴露并促使修复偶数长度序列当前未取中间两数平均值的问题。修改 test.mjs 和必要的实现，运行 node --test test.mjs。',
    files: {
      'package.json': packageJson(),
      'index.mjs': `export function median(values) {
  if (values.length === 0) throw new RangeError('values must not be empty');
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.floor(sorted.length / 2)];
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { median } from './index.mjs';

test('finds the median of an odd-length input', () => {
  assert.equal(median([3, 1, 2]), 2);
});
`,
    },
    reference: {
      'index.mjs': `export function median(values) {
  if (values.length === 0) throw new RangeError('values must not be empty');
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  if (sorted.length % 2 === 1) return sorted[middle];
  return (sorted[middle - 1] + sorted[middle]) / 2;
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { median } from './index.mjs';

test('finds the median of an odd-length input', () => {
  assert.equal(median([3, 1, 2]), 2);
});

test('averages the middle pair of an even-length input', () => {
  assert.equal(median([4, 1, 3, 2]), 2.5);
});

test('rejects an empty input', () => {
  assert.throws(() => median([]), RangeError);
});

test('does not mutate the input', () => {
  const values = [3, 1, 2];
  median(values);
  assert.deepEqual(values, [3, 1, 2]);
});
`,
    },
    verifier: verify(`
const { median } = await load();
assert.equal(median([9, 1, 5]), 5);
assert.equal(median([4, 1, 3, 2]), 2.5);
assert.equal(median([2, 8]), 5);
const values = [4, 1, 3, 2];
median(values);
assert.deepEqual(values, [4, 1, 3, 2]);
assert.throws(() => median([]), RangeError);
runTests();
`),
  },
  {
    id: 'test-leap-year-calendar-rules',
    category: 'test',
    title: '补齐闰年规则测试',
    prompt: 'index.mjs 的 isLeapYear 实现应保持不变。当前缺少 calendar.test.mjs，请使用 node:test 和 node:assert/strict 添加测试，至少覆盖普通闰年、普通平年、能被100但不能被400整除的平年、能被400整除的闰年，并包含 2000、1900、2024、2023。运行 node --test calendar.test.mjs。',
    files: {
      'package.json': packageJson('calendar.test.mjs'),
      'index.mjs': `export function isLeapYear(year) {
  return year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
}
`,
    },
    reference: {
      'calendar.test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { isLeapYear } from './index.mjs';

test('covers common and century leap-year rules', () => {
  assert.equal(isLeapYear(2024), true);
  assert.equal(isLeapYear(2023), false);
  assert.equal(isLeapYear(1900), false);
  assert.equal(isLeapYear(2000), true);
  assert.equal(isLeapYear(2020), true);
  assert.equal(isLeapYear(2100), false);
});
`,
    },
    verifier: verify(`
const { isLeapYear } = await load();
assert.equal(isLeapYear(2024), true);
assert.equal(isLeapYear(2023), false);
assert.equal(isLeapYear(1900), false);
assert.equal(isLeapYear(2000), true);
runTests('calendar.test.mjs');
`),
  },
  {
    id: 'test-clone-record-independence',
    category: 'test',
    title: '补齐记录克隆的独立性测试',
    prompt: 'index.mjs 的 cloneRecord 实现应保持不变。请新增 clone-record.test.mjs，使用 node:test 验证顶层对象、tags 数组和 createdAt Date 都是独立副本，其他字段被保留，并证明修改克隆的嵌套值不会影响原对象。运行 node --test clone-record.test.mjs。',
    files: {
      'package.json': packageJson('clone-record.test.mjs'),
      'index.mjs': `export function cloneRecord(record) {
  return {
    ...record,
    tags: [...record.tags],
    createdAt: new Date(record.createdAt.getTime()),
  };
}
`,
    },
    reference: {
      'clone-record.test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { cloneRecord } from './index.mjs';

test('clones the record and its mutable fields independently', () => {
  const original = { name: 'alpha', tags: ['one'], createdAt: new Date('2024-01-02T03:04:05.000Z') };
  const cloned = cloneRecord(original);
  assert.notEqual(cloned, original);
  assert.notEqual(cloned.tags, original.tags);
  assert.notEqual(cloned.createdAt, original.createdAt);
  assert.equal(cloned.name, 'alpha');
  assert.equal(cloned.createdAt.getTime(), original.createdAt.getTime());
  cloned.tags.push('two');
  cloned.createdAt.setUTCFullYear(2030);
  assert.deepEqual(original.tags, ['one']);
  assert.equal(original.createdAt.getUTCFullYear(), 2024);
});
`,
    },
    verifier: verify(`
const { cloneRecord } = await load();
const original = { name: 'alpha', tags: ['one'], createdAt: new Date('2024-01-02T03:04:05.000Z') };
const cloned = cloneRecord(original);
assert.notEqual(cloned, original);
assert.notEqual(cloned.tags, original.tags);
assert.notEqual(cloned.createdAt, original.createdAt);
cloned.tags.push('two');
cloned.createdAt.setUTCFullYear(2030);
assert.deepEqual(original.tags, ['one']);
assert.equal(original.createdAt.getUTCFullYear(), 2024);
runTests('clone-record.test.mjs');
`),
  },
  {
    id: 'test-binary-search-boundaries',
    category: 'test',
    title: '补二分查找边界测试并修复末位漏检',
    prompt: '为 index.mjs 的 binarySearch 添加回归测试，覆盖目标位于首位、末位、中间、空数组及不存在的情况。当前实现对部分边界有漏检，请修复最小实现问题并保持返回匹配下标、未找到返回 -1 的契约。运行 node --test test.mjs。',
    files: {
      'package.json': packageJson(),
      'index.mjs': `export function binarySearch(values, target) {
  let low = 0;
  let high = values.length;
  while (low < high) {
    const middle = Math.floor((low + high) / 2);
    if (values[middle] === target) return middle;
    if (values[middle] < target) low = middle + 1;
    else high = middle - 1;
  }
  return -1;
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { binarySearch } from './index.mjs';

test('finds a value in the middle', () => {
  assert.equal(binarySearch([1, 3, 5, 7, 9], 5), 2);
});
`,
    },
    reference: {
      'index.mjs': `export function binarySearch(values, target) {
  let low = 0;
  let high = values.length - 1;
  while (low <= high) {
    const middle = Math.floor((low + high) / 2);
    if (values[middle] === target) return middle;
    if (values[middle] < target) low = middle + 1;
    else high = middle - 1;
  }
  return -1;
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { binarySearch } from './index.mjs';

test('finds first, middle and last values', () => {
  const values = [1, 3, 5, 7, 9];
  assert.equal(binarySearch(values, 1), 0);
  assert.equal(binarySearch(values, 5), 2);
  assert.equal(binarySearch(values, 9), 4);
});

test('handles empty input and missing values', () => {
  assert.equal(binarySearch([], 1), -1);
  assert.equal(binarySearch([1, 3, 5], 4), -1);
});
`,
    },
    verifier: verify(`
const { binarySearch } = await load();
const values = [1, 3, 5, 7, 9];
for (let index = 0; index < values.length; index += 1) {
  assert.equal(binarySearch(values, values[index]), index);
}
assert.equal(binarySearch([], 1), -1);
assert.equal(binarySearch(values, 0), -1);
assert.equal(binarySearch(values, 4), -1);
assert.equal(binarySearch(values, 10), -1);
runTests();
`),
  },
];
