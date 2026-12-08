import { packageJson, verify } from './support.mjs';

export const featureTasks = [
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
];
