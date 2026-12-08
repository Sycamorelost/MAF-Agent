import { packageJson, verify } from './support.mjs';

export const testTasks = [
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
