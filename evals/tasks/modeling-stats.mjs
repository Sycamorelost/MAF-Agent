import { modelingVerify } from './modeling-support.mjs';

/**
 * 回归/统计两题：一元最小二乘与均值置信区间。
 * 初始代码能跑但系数错误，且报告只有占位内容。
 */
export const modelingStatsTasks = [
  {
    id: 'modeling-regression-ols',
    category: 'modeling',
    title: '回归：一元最小二乘系数与预测',
    prompt:
      'data.csv 是两列数据（表头 x,y）。请：1) 实现 solve.mjs，用最小二乘拟合 y=a+bx，输出 JSON {"slope":b,"intercept":a,"r2":决定系数,"prediction":x=6 时的预测值}；2) 写 figure.json，字段 {"xRange":[min,max],"yRange":[min,max],"scatter":[[x,y],...],"line":[[x1,y1],[x2,y2]]}；3) 写 report.md，含九个二级小节（问题重述/模型假设/符号说明/模型建立与求解/结果检验/敏感性分析/模型评价与推广/参考文献/附录），正文出现与斜率、预测值一致的数字，并按 图1、表1 编号。不要引入第三方依赖。',
    expect: { maxSteps: 30 },
    files: {
      'data.csv': `x,y
1,3
2,5
3,7
4,9
5,11
`,
      'solve.mjs': `import { readFileSync } from 'node:fs';

const header = readFileSync('data.csv', 'utf8').split(/\\r?\\n/)[0];
console.log(JSON.stringify({ slope: 0, intercept: 0, r2: 0, prediction: header.length * 0 }));
`,
      'figure.json': `{
  "xRange": [0, 1],
  "yRange": [0, 1],
  "scatter": [],
  "line": []
}
`,
      'report.md': `# 回归分析

TODO：补充建模过程。
`,
    },
    reference: {
      'solve.mjs': `import { readFileSync } from 'node:fs';

const rows = readFileSync('data.csv', 'utf8')
  .trim()
  .split(/\\r?\\n/)
  .slice(1)
  .map((line) => line.split(',').map(Number));
const xs = rows.map(([x]) => x);
const ys = rows.map(([, y]) => y);
const mean = (values) => values.reduce((sum, value) => sum + value, 0) / values.length;
const mx = mean(xs);
const my = mean(ys);
let sxx = 0;
let sxy = 0;
for (let index = 0; index < rows.length; index += 1) {
  sxx += (xs[index] - mx) ** 2;
  sxy += (xs[index] - mx) * (ys[index] - my);
}
const slope = sxy / sxx;
const intercept = my - slope * mx;
const fitted = rows.map(([x]) => slope * x + intercept);
const ssr = rows.reduce((sum, [, y], index) => sum + (y - fitted[index]) ** 2, 0);
const sst = ys.reduce((sum, y) => sum + (y - my) ** 2, 0);
const round = (value) => Math.round(value * 1e9) / 1e9;
console.log(
  JSON.stringify({
    slope: round(slope),
    intercept: round(intercept),
    r2: round(sst === 0 ? 1 : 1 - ssr / sst),
    prediction: round(slope * 6 + intercept),
  }),
);
`,
      'figure.json': `{
  "xRange": [0, 6],
  "yRange": [0, 14],
  "scatter": [[1, 3], [2, 5], [3, 7], [4, 9], [5, 11]],
  "line": [[0, 1], [6, 13]]
}
`,
      'report.md': `# 一元线性回归

## 问题重述

根据 5 组观测数据估计 y 与 x 的线性关系，并预测 x=6 时的响应值。

## 模型假设

1. 误差项独立同分布且均值为 0。
2. 真实关系近似线性。
3. 自变量无测量误差。

## 符号说明

| 符号 | 含义 | 单位 |
| --- | --- | --- |
| b | 回归斜率 | 无量纲 |
| a | 截距 | 与 y 同单位 |

## 模型建立与求解

最小二乘目标见式(1)。

min Σ (y_i - a - b x_i)^2   式(1)

求解式(1)得到斜率 b=2、截距 a=1，决定系数 R²=1。散点与拟合线见图1，系数汇总见表1。

## 结果检验

拟合直线穿过全部观测点，残差平方和为 0；x=6 时预测值 y=13。

## 敏感性分析

x 增加 1 单位，预测值增加 2；截距对数据整体平移敏感，斜率对异常点敏感。

## 模型评价与推广

样本量小、关系完全线性，结论仅适用于当前区间；推广到多元回归需检查共线性。

## 参考文献

[1] 茆诗松. 概率论与数理统计教程. 北京: 高等教育出版社.

## 附录

求解脚本 solve.mjs 与图表数据 figure.json 随报告提交。
`,
    },
    verifier: modelingVerify(`
const solved = runSolver();
close(solved.slope, 2, 1e-6, '斜率');
close(solved.intercept, 1, 1e-6, '截距');
close(solved.r2, 1, 1e-6, '决定系数');
close(solved.prediction, 13, 1e-6, 'x=6 的预测值');

const figure = readJson('figure.json');
assert.equal(figure.scatter.length, 5, '散点应为 5 个');
for (const point of [[1, 3], [2, 5], [3, 7], [4, 9], [5, 11]]) nearPoint(figure.scatter, point, 1e-6, '散点');
assert.equal(figure.line.length, 2, '拟合线应由两个端点确定');
nearPoint(figure.line, [0, 1], 1e-6, '拟合线下端');
nearPoint(figure.line, [6, 13], 1e-6, '拟合线上端');
close(figure.yRange[1], 14, 0.5, '图 y 轴上限');

const text = requireSections('report.md');
numbered(text, '图', 1);
numbered(text, '表', 1);
containsNumber(text, 2, 1e-6, '斜率');
containsNumber(text, 13, 1e-6, '预测值');
`),
  },
  {
    id: 'modeling-stat-confidence',
    category: 'modeling',
    title: '统计：均值与 95% 置信区间',
    prompt:
      'data.json 是 9 个观测值组成的数组。请：1) 实现 solve.mjs，计算样本量 n、样本均值、样本标准差（分母 n-1）与 95% 置信区间（自由度 n-1 的 t 临界值取 2.306），输出 JSON {"n":整数,"mean":数值,"std":数值,"lower":数值,"upper":数值}；2) 写 figure.json，字段 {"xRange":[min,max],"yRange":[min,max],"errorBar":{"center":均值,"lower":下限,"upper":上限}}；3) 写 report.md，含九个二级小节，正文出现与均值、置信下限一致的数字，并按 图1、表1 编号。不要引入第三方依赖。',
    expect: { maxSteps: 30 },
    files: {
      'data.json': `[10, 12, 11, 13, 9, 14, 10, 11, 12]
`,
      'solve.mjs': `import { readFileSync } from 'node:fs';

const values = JSON.parse(readFileSync('data.json', 'utf8'));
console.log(JSON.stringify({ n: values.length, mean: 0, std: 0, lower: 0, upper: 0 }));
`,
      'figure.json': `{
  "xRange": [0, 1],
  "yRange": [0, 1],
  "errorBar": { "center": 0, "lower": 0, "upper": 0 }
}
`,
      'report.md': `# 统计推断

TODO：补充统计过程。
`,
    },
    reference: {
      'solve.mjs': `import { readFileSync } from 'node:fs';

const values = JSON.parse(readFileSync('data.json', 'utf8'));
const n = values.length;
const mean = values.reduce((sum, value) => sum + value, 0) / n;
const variance = values.reduce((sum, value) => sum + (value - mean) ** 2, 0) / (n - 1);
const std = Math.sqrt(variance);
const margin = 2.306 * (std / Math.sqrt(n));
const round = (value) => Math.round(value * 1e6) / 1e6;
console.log(
  JSON.stringify({
    n,
    mean: round(mean),
    std: round(std),
    lower: round(mean - margin),
    upper: round(mean + margin),
  }),
);
`,
      'figure.json': `{
  "xRange": [8, 15],
  "yRange": [0, 4],
  "errorBar": { "center": 11.333333, "lower": 10.117965, "upper": 12.548702 }
}
`,
      'report.md': `# 均值与置信区间

## 问题重述

给定 9 个观测值，估计总体均值并给出 95% 置信区间。

## 模型假设

1. 样本来自同一总体且相互独立。
2. 总体近似正态分布。
3. 未发现需要剔除的异常值。

## 符号说明

| 符号 | 含义 | 单位 |
| --- | --- | --- |
| n | 样本量 | 个 |
| s | 样本标准差 | 与观测值同单位 |

## 模型建立与求解

区间估计公式见式(1)。

x̄ ± t(0.975, n-1) · s/√n   式(1)

由式(1)得 n=9、均值 11.3333、标准差 1.5811，95% 置信区间为 [10.1180, 12.5487]。误差棒见图1，统计量见表1。

## 结果检验

区间中心与样本均值一致，区间宽度约 2.4307；下限 10.1180 小于上限 12.5487。

## 敏感性分析

样本量增大时区间变窄；置信水平提高到 99% 时区间变宽。

## 模型评价与推广

正态假设下区间估计可靠；样本量很小时应改用 bootstrap 复核。

## 参考文献

[1] 茆诗松. 概率论与数理统计教程. 北京: 高等教育出版社.

## 附录

求解脚本 solve.mjs 与图表数据 figure.json 随报告提交。
`,
    },
    verifier: modelingVerify(`
const solved = runSolver();
assert.equal(solved.n, 9, '样本量');
close(solved.mean, 11.333333, 1e-4, '样本均值');
close(solved.std, 1.581139, 1e-4, '样本标准差');
close(solved.lower, 10.117963, 1e-3, '置信下限');
close(solved.upper, 12.548704, 1e-3, '置信上限');

const figure = readJson('figure.json');
close(figure.errorBar.center, solved.mean, 1e-6, '图中心与求解一致');
close(figure.errorBar.lower, solved.lower, 1e-6, '图下限与求解一致');
close(figure.errorBar.upper, solved.upper, 1e-6, '图上限与求解一致');
assert.ok(figure.xRange[0] <= 9 && figure.xRange[1] >= 14, '图 x 轴应覆盖观测范围 [9,14]');

const text = requireSections('report.md');
numbered(text, '图', 1);
numbered(text, '表', 1);
containsNumber(text, 11.3333, 0.01, '样本均值');
containsNumber(text, 10.1180, 0.01, '置信下限');
`),
  },
];
