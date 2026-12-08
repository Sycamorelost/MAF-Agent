import { packageJson, verify } from './support.mjs';

/**
 * 多文件 repo 任务(A3):缺陷/需求横跨 2 个以上文件,只改单文件无法通过验证。
 *
 * 这两题用来覆盖「跨文件定位 + 修改点分散」的场景;`expect` 只用于过程断言,
 * 不影响 self-test 的「原始失败 / 参考通过」判定。
 */
export const multifileTasks = [
  {
    id: 'multifile-cart-rounding',
    category: 'bugfix',
    title: '购物车合计的跨文件舍入',
    prompt:
      '仓库是一个小型购物车模块:money.mjs 提供舍入工具,cart.mjs 计算行小计与合计,index.mjs 是对外入口。现在合计存在浮点误差(0.1*3 + 0.2*3 得不到 0.9),且 index.mjs 没有导出 cartTotal。请修复合计舍入并从入口导出 cartTotal;行小计行为与已有测试不得改变。运行 node --test test.mjs 验证。',
    expect: { maxSteps: 12, ranTests: true },
    files: {
      'package.json': packageJson(),
      'src/money.mjs': `export function round2(value) {
  return Math.round(value * 100) / 100;
}
`,
      'src/cart.mjs': `import { round2 } from './money.mjs';

export function lineTotal(item) {
  return round2(item.price * item.qty);
}

export function cartTotal(items) {
  return items.reduce((sum, item) => sum + lineTotal(item), 0);
}
`,
      'index.mjs': `export { lineTotal } from './src/cart.mjs';
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { lineTotal } from './index.mjs';

test('line total keeps two decimals', () => {
  assert.equal(lineTotal({ price: 19.99, qty: 3 }), 59.97);
});
`,
    },
    reference: {
      'index.mjs': `export { cartTotal, lineTotal } from './src/cart.mjs';
`,
      'src/cart.mjs': `import { round2 } from './money.mjs';

export function lineTotal(item) {
  return round2(item.price * item.qty);
}

export function cartTotal(items) {
  return round2(items.reduce((sum, item) => sum + lineTotal(item), 0));
}
`,
    },
    verifier: verify(`
const { cartTotal, lineTotal } = await load('index.mjs');
assert.equal(lineTotal({ price: 0.1, qty: 3 }), 0.3);
assert.equal(cartTotal([]), 0);
assert.equal(cartTotal([{ price: 0.1, qty: 3 }, { price: 0.2, qty: 3 }]), 0.9);
assert.equal(cartTotal([{ price: 19.99, qty: 3 }, { price: 0.01, qty: 1 }]), 59.98);
runTests();
`),
  },
  {
    id: 'multifile-cli-max-command',
    category: 'feature',
    title: '为小型 CLI 增加 max/min 子命令',
    prompt:
      '仓库是一个极简 CLI:registry.mjs 存子命令,commands.mjs 注册 sum/avg,index.mjs 提供 run(argv)。当前 index.mjs 只把第一个参数传给子命令,所以多参数命令都不对。请:1) 让 run 把全部参数传给子命令;2) 在 commands.mjs 注册 max 与 min(返回字符串形式的数字);3) 未知子命令仍返回 null。已有 sum/avg 行为不得改变。运行 node --test test.mjs。',
    expect: { maxSteps: 15, ranTests: true },
    files: {
      'package.json': packageJson(),
      'src/registry.mjs': `const handlers = new Map();

export function register(name, handler) {
  handlers.set(name, handler);
}

export function get(name) {
  return handlers.get(name) ?? null;
}
`,
      'src/commands.mjs': `import { register } from './registry.mjs';

const numbers = (args) => args.map((value) => Number(value));

register('sum', (args) => String(numbers(args).reduce((a, b) => a + b, 0)));

register('avg', (args) => {
  const values = numbers(args);
  return String(values.reduce((a, b) => a + b, 0) / values.length);
});
`,
      'index.mjs': `import './src/commands.mjs';
import { get } from './src/registry.mjs';

export function run(argv) {
  const [name, ...rest] = argv;
  const handler = get(name);
  return handler ? handler(rest[0]) : null;
}
`,
      'test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { run } from './index.mjs';

test('sum adds every argument', () => {
  assert.equal(run(['sum', '1', '2', '3']), '6');
});
`,
    },
    reference: {
      'index.mjs': `import './src/commands.mjs';
import { get } from './src/registry.mjs';

export function run(argv) {
  const [name, ...rest] = argv;
  const handler = get(name);
  return handler ? handler(rest) : null;
}
`,
      'src/commands.mjs': `import { register } from './registry.mjs';

const numbers = (args) => args.map((value) => Number(value));

register('sum', (args) => String(numbers(args).reduce((a, b) => a + b, 0)));

register('avg', (args) => {
  const values = numbers(args);
  return String(values.reduce((a, b) => a + b, 0) / values.length);
});

register('max', (args) => String(Math.max(...numbers(args))));

register('min', (args) => String(Math.min(...numbers(args))));
`,
    },
    verifier: verify(`
const { run } = await load('index.mjs');
assert.equal(run(['sum', '1', '2', '3']), '6');
assert.equal(run(['avg', '2', '4']), '3');
assert.equal(run(['max', '3', '9', '2']), '9');
assert.equal(run(['min', '3', '9', '2']), '2');
assert.equal(run(['unknown', '1']), null);
assert.equal(run([]), null);
runTests();
`),
  },
];
