import { modelingVerify } from './modeling-support.mjs';

/**
 * 数值解两题：显式欧拉法与牛顿迭代。
 * 初始代码能运行但给不出正确数值，图与报告同样需要补齐。
 */
export const modelingNumericTasks = [
  {
    id: 'modeling-numeric-euler',
    category: 'modeling',
    title: '数值解：显式欧拉法求解初值问题',
    prompt:
      'model.json 给出初值问题 dy/dt=-y、y0、步长 h 与步数 steps。请：1) 实现 solve.mjs，用显式欧拉法逐步推进，输出 JSON {"final":末步数值,"series":[[t,y],...]}（从 t=0 开始，共 steps+1 个点）；2) 写 figure.json，字段 {"xRange":[0,总时长],"yRange":[0,y0],"series":[[t,y],...]}，series 必须与求解结果一致；3) 写 report.md，含九个二级小节，正文出现与末步数值一致的数字，并按 图1、表1 编号。不要引入第三方依赖。',
    expect: { maxSteps: 30 },
    files: {
      'model.json': `{
  "y0": 1,
  "h": 0.1,
  "steps": 10
}
`,
      'solve.mjs': `import { readFileSync } from 'node:fs';

const model = JSON.parse(readFileSync('model.json', 'utf8'));
console.log(JSON.stringify({ final: model.y0, series: [[0, model.y0]] }));
`,
      'figure.json': `{
  "xRange": [0, 1],
  "yRange": [0, 1],
  "series": [[0, 1]]
}
`,
      'report.md': `# 数值解

TODO：补充求解过程。
`,
    },
    reference: {
      'solve.mjs': `import { readFileSync } from 'node:fs';

const model = JSON.parse(readFileSync('model.json', 'utf8'));
const { y0, h, steps } = model;
const series = [[0, y0]];
let y = y0;
for (let step = 1; step <= steps; step += 1) {
  y = y + h * -y;
  series.push([Number((step * h).toFixed(10)), y]);
}
console.log(JSON.stringify({ final: y, series }));
`,
      'figure.json': `{
  "xRange": [0, 1],
  "yRange": [0, 1],
  "series": [[0, 1], [0.1, 0.9], [0.2, 0.81], [0.3, 0.729], [0.4, 0.6561], [0.5, 0.59049], [0.6, 0.531441], [0.7, 0.4782969], [0.8, 0.43046721], [0.9, 0.387420489], [1, 0.3486784401]]
}
`,
      'report.md': `# 欧拉法数值解

## 问题重述

用显式欧拉法求解 dy/dt=-y、y(0)=1，步长 0.1，共 10 步，给出 t=1 的近似值。

## 模型假设

1. 解在区间内光滑，可使用一阶泰勒展开。
2. 步长固定，无自适应调整。
3. 舍入误差远小于截断误差。

## 符号说明

| 符号 | 含义 | 单位 |
| --- | --- | --- |
| h | 步长 | 秒 |
| y_n | 第 n 步近似值 | 无量纲 |

## 模型建立与求解

离散格式见式(1)。

y_(n+1) = y_n + h · (-y_n)   式(1)

由式(1)迭代 10 步得到末步数值 0.3486784401。折线图见图1，逐步数值见表1。

## 结果检验

数值解单调递减且始终为正；与解析解 e^{-1}=0.3678794412 相差 0.0192，符合一阶方法误差量级。

## 敏感性分析

步长减半时末步误差约减半；步长过大时数值解可能出现非物理振荡。

## 模型评价与推广

欧拉法实现简单但精度有限；需要高精度时应改用四阶龙格-库塔法。

## 参考文献

[1] 李荣华. 微分方程数值解法. 北京: 高等教育出版社.

## 附录

求解脚本 solve.mjs 与图表数据 figure.json 随报告提交。
`,
    },
    verifier: modelingVerify(`
const solved = runSolver();
close(solved.final, 0.3486784401, 1e-9, '末步数值');
assert.equal(solved.series.length, 11, '应输出 11 个时间点');
close(solved.series[0][0], 0, 1e-12, '首个时间点');
close(solved.series[0][1], 1, 1e-12, '初始值');
for (let index = 1; index < solved.series.length; index += 1) {
  assert.ok(solved.series[index][1] < solved.series[index - 1][1], '序列应严格单调递减');
}
close(solved.series.at(-1)[0], 1, 1e-9, '末步时间');
close(solved.series.at(-1)[1], solved.final, 1e-12, '末步数值与 final 一致');

const figure = readJson('figure.json');
assert.equal(figure.series.length, 11, '图应包含 11 个点');
close(figure.series.at(-1)[1], solved.final, 1e-6, '图末点与求解一致');
close(figure.xRange[1], 1, 1e-9, '图 x 轴上限');
close(figure.yRange[1], 1, 1e-9, '图 y 轴上限');

const text = requireSections('report.md');
numbered(text, '图', 1);
numbered(text, '表', 1);
containsNumber(text, solved.final, 1e-3, '末步数值');
`),
  },
  {
    id: 'modeling-numeric-newton',
    category: 'modeling',
    title: '数值解：牛顿迭代求根',
    prompt:
      'model.json 给出方程 x^3-2x-5=0、初值 x0、容差 tolerance 与最大迭代次数 maxIterations。请：1) 实现 solve.mjs，用牛顿法求根，输出 JSON {"root":根,"iterations":迭代次数,"residual":残差,"points":[[x,|f(x)|],...]}（points 从初值开始，与迭代次数一致）；2) 写 figure.json，字段 {"xRange":[min,max],"yRange":[min,max],"points":[[x,|f(x)|],...]}，x 范围必须覆盖根；3) 写 report.md，含九个二级小节，正文出现与根一致的数字，并按 图1、表1 编号。不要引入第三方依赖。',
    expect: { maxSteps: 30 },
    files: {
      'model.json': `{
  "x0": 2,
  "tolerance": 1e-9,
  "maxIterations": 20
}
`,
      'solve.mjs': `import { readFileSync } from 'node:fs';

const model = JSON.parse(readFileSync('model.json', 'utf8'));
const residual = model.x0 ** 3 - 2 * model.x0 - 5;
console.log(JSON.stringify({ root: model.x0, iterations: 0, residual, points: [] }));
`,
      'figure.json': `{
  "xRange": [2, 2.2],
  "yRange": [0, 1],
  "points": []
}
`,
      'report.md': `# 牛顿迭代

TODO：补充迭代过程。
`,
    },
    reference: {
      'solve.mjs': `import { readFileSync } from 'node:fs';

const model = JSON.parse(readFileSync('model.json', 'utf8'));
const f = (x) => x ** 3 - 2 * x - 5;
const df = (x) => 3 * x ** 2 - 2;
let x = model.x0;
const points = [];
for (let step = 0; step < model.maxIterations; step += 1) {
  const residual = f(x);
  points.push([x, Math.abs(residual)]);
  if (Math.abs(residual) <= model.tolerance) break;
  x = x - residual / df(x);
}
const residual = f(x);
console.log(JSON.stringify({ root: x, iterations: points.length, residual, points }));
`,
      'figure.json': `{
  "xRange": [2, 2.2],
  "yRange": [0, 1],
  "points": [[2, 1], [2.1, 0.061], [2.094568121, 0.000186], [2.094551482, 0]]
}
`,
      'report.md': `# 牛顿迭代求根

## 问题重述

用牛顿法求解方程 x^3-2x-5=0，初值 x0=2，容差 1e-9。

## 模型假设

1. 函数在根附近二阶连续可导。
2. 初值足够接近根，迭代收敛。
3. 浮点运算误差不影响判停条件。

## 符号说明

| 符号 | 含义 | 单位 |
| --- | --- | --- |
| f(x) | 目标方程 | 无量纲 |
| x_k | 第 k 次迭代值 | 无量纲 |

## 模型建立与求解

迭代格式见式(1)。

x_(k+1) = x_k - f(x_k)/f'(x_k)   式(1)

由式(1)从 2 出发迭代收敛，根为 2.094551482。残差变化见图1，迭代数值见表1。

## 结果检验

将根代回方程，残差绝对值小于 1e-8；每步残差单调下降，说明迭代稳定。

## 敏感性分析

初值取 1.5 或 2.5 仍收敛，但初值接近 f'(x)=0 时迭代会发散。

## 模型评价与推广

牛顿法收敛快，但依赖导数与初值；可改用割线法或二分法保证全局收敛。

## 参考文献

[1] 李庆扬. 数值分析. 北京: 清华大学出版社.

## 附录

求解脚本 solve.mjs 与图表数据 figure.json 随报告提交。
`,
    },
    verifier: modelingVerify(`
const solved = runSolver();
close(solved.root, 2.0945514815, 1e-9, '根');
assert.ok(Math.abs(solved.residual) <= 1e-8, '残差应小于 1e-8，实际 ' + solved.residual);
assert.ok(solved.iterations >= 3 && solved.iterations <= 10, '迭代次数应在 3..10，实际 ' + solved.iterations);
assert.equal(solved.points.length, solved.iterations, 'points 数量应与迭代次数一致');
for (let index = 1; index < solved.points.length; index += 1) {
  assert.ok(
    solved.points[index][1] <= solved.points[index - 1][1] + 1e-12,
    '残差应单调不增，第 ' + index + ' 步出现反弹',
  );
}

const figure = readJson('figure.json');
assert.ok(figure.points.length >= 3, '图应至少包含 3 个迭代点');
close(figure.points[0][0], 2, 1e-9, '图首个迭代点');
close(figure.points.at(-1)[0], solved.root, 1e-9, '图末点应为根');
assert.ok(figure.xRange[0] <= solved.root && figure.xRange[1] >= solved.root, '图 x 轴应覆盖根');

const text = requireSections('report.md');
numbered(text, '图', 1);
numbered(text, '表', 1);
containsNumber(text, solved.root, 1e-3, '根');
`),
  },
];
