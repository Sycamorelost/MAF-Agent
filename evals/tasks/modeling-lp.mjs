import { modelingVerify } from './modeling-support.mjs';

/**
 * 线性规划两题：可行域顶点枚举 + 运输问题最小成本。
 * 初始代码能运行但结果错误，迫使模型自己求解并把数字写进图表与报告。
 */
export const modelingLpTasks = [
  {
    id: 'modeling-lp-production',
    category: 'modeling',
    title: '线性规划：生产计划最优值',
    prompt:
      '这是一个二维线性规划题：model.json 给出单件利润 profit=[px,py] 与约束 constraints=[[a,b,上限],...]，变量 x,y≥0。请：1) 实现 solve.mjs，读 model.json 用顶点枚举求最优解，向 stdout 输出 JSON {"x":数值,"y":数值,"optimum":数值}；2) 写 figure.json，字段 {"xRange":[min,max],"yRange":[min,max],"vertices":[[x,y],...]}，坐标范围要覆盖可行域、vertices 列出全部可行域顶点；3) 写 report.md，必须含九个二级小节（问题重述/模型假设/符号说明/模型建立与求解/结果检验/敏感性分析/模型评价与推广/参考文献/附录），正文出现与 optimum 一致的数字，并按 图1、表1 编号。不要引入第三方依赖，node solve.mjs 必须可直接运行。',
    expect: { maxSteps: 30 },
    files: {
      'model.json': `{
  "profit": [3, 2],
  "constraints": [[1, 1, 4], [1, 3, 6]]
}
`,
      'solve.mjs': `import { readFileSync } from 'node:fs';

const model = JSON.parse(readFileSync('model.json', 'utf8'));
console.log(JSON.stringify({ x: 0, y: 0, optimum: 0 + model.profit[0] * 0 }));
`,
      'figure.json': `{
  "xRange": [0, 1],
  "yRange": [0, 1],
  "vertices": [[0, 0]]
}
`,
      'report.md': `# 生产计划

TODO：补充建模过程。
`,
    },
    reference: {
      'solve.mjs': `import { readFileSync } from 'node:fs';

const model = JSON.parse(readFileSync('model.json', 'utf8'));
const [cx, cy] = model.profit;
const rows = model.constraints;
const points = [[0, 0]];
for (const [a, b, limit] of rows) {
  if (a !== 0) points.push([limit / a, 0]);
  if (b !== 0) points.push([0, limit / b]);
}
for (let i = 0; i < rows.length; i += 1) {
  for (let j = i + 1; j < rows.length; j += 1) {
    const [a1, b1, c1] = rows[i];
    const [a2, b2, c2] = rows[j];
    const det = a1 * b2 - a2 * b1;
    if (Math.abs(det) < 1e-12) continue;
    points.push([(c1 * b2 - c2 * b1) / det, (a1 * c2 - a2 * c1) / det]);
  }
}
const feasible = points.filter(
  ([x, y]) => x >= -1e-9 && y >= -1e-9 && rows.every(([a, b, limit]) => a * x + b * y <= limit + 1e-9),
);
let best = feasible[0];
for (const point of feasible) {
  if (cx * point[0] + cy * point[1] > cx * best[0] + cy * best[1]) best = point;
}
const round = (value) => Math.round(value * 1e9) / 1e9;
console.log(JSON.stringify({ x: round(best[0]), y: round(best[1]), optimum: round(cx * best[0] + cy * best[1]) }));
`,
      'figure.json': `{
  "xRange": [0, 4.5],
  "yRange": [0, 2.5],
  "vertices": [[0, 0], [4, 0], [3, 1], [0, 2]]
}
`,
      'report.md': `# 生产计划线性规划

## 问题重述

在两条资源约束下最大化利润，决策变量为两种产品的产量 x 与 y。

## 模型假设

1. 单件利润与产量无关，可线性叠加。
2. 资源消耗系数固定，不随批量变化。
3. 产量连续可分割，允许小数。

## 符号说明

| 符号 | 含义 | 单位 |
| --- | --- | --- |
| x | 产品甲产量 | 件 |
| y | 产品乙产量 | 件 |

## 模型建立与求解

目标函数见式(1)，约束见式(2)。

max Z = 3x + 2y   式(1)

x + y ≤ 4，x + 3y ≤ 6，x,y ≥ 0   式(2)

由式(1)与式(2)做顶点枚举，得到最优解 x=4、y=0。

图1 给出可行域与顶点，表1 列出各顶点目标值。

## 结果检验

将 x=4、y=0 代回约束，均未越界；最优值 Z=12，与顶点枚举结果一致。

## 敏感性分析

第一条约束右端增加 1 单位时，最优值提高 3；第二条约束右端增加 1 单位时，最优值不变。

## 模型评价与推广

模型假设强、求解快，适合小规模生产计划；规模扩大时应改用单纯形法或整数规划。

## 参考文献

[1] 运筹学教材编写组. 运筹学. 北京: 清华大学出版社.

## 附录

求解脚本 solve.mjs 与图表数据 figure.json 随报告提交。
`,
    },
    verifier: modelingVerify(`
const solved = runSolver();
close(solved.x, 4, 1e-6, '最优解 x');
close(solved.y, 0, 1e-6, '最优解 y');
close(solved.optimum, 12, 1e-6, '最优值');

const figure = readJson('figure.json');
close(figure.xRange[0], 0, 0.5, '图 x 轴下限');
close(figure.xRange[1], 4.5, 0.5, '图 x 轴上限');
close(figure.yRange[1], 2.5, 0.5, '图 y 轴上限');
assert.equal(figure.vertices.length, 4, '可行域顶点应为 4 个');
for (const point of [[0, 0], [4, 0], [3, 1], [0, 2]]) nearPoint(figure.vertices, point, 1e-6, '可行域顶点');

const text = requireSections('report.md');
numbered(text, '图', 1);
numbered(text, '表', 1);
containsNumber(text, 12, 1e-6, '最优值');
`),
  },
  {
    id: 'modeling-lp-transport',
    category: 'modeling',
    title: '线性规划：运输问题最小成本',
    prompt:
      '这是平衡运输问题：model.json 含 supply（产地供应量）、demand（销地需求量）与 cost（单位运价）。请：1) 实现 solve.mjs，读 model.json 求最小运费方案，输出 JSON {"routes":[{"from":产地,"to":销地,"units":数量},...],"cost":总运费}；2) 写 figure.json，字段 {"xRange":[0,最大供应],"yRange":[0,最大需求],"series":[{"from":...,"to":...,"units":...},...]}；3) 写 report.md，含九个二级小节，正文出现与总运费一致的数字，并按 图1、表1 编号。不要引入第三方依赖。',
    expect: { maxSteps: 30 },
    files: {
      'model.json': `{
  "supply": { "A": 30, "B": 20 },
  "demand": { "X": 25, "Y": 25 },
  "cost": { "A": { "X": 4, "Y": 6 }, "B": { "X": 5, "Y": 3 } }
}
`,
      'solve.mjs': `import { readFileSync } from 'node:fs';

const model = JSON.parse(readFileSync('model.json', 'utf8'));
console.log(JSON.stringify({ routes: [], cost: 0 + Object.keys(model.supply).length * 0 }));
`,
      'figure.json': `{
  "xRange": [0, 1],
  "yRange": [0, 1],
  "series": []
}
`,
      'report.md': `# 运输问题

TODO：补充求解过程。
`,
    },
    reference: {
      'solve.mjs': `import { readFileSync } from 'node:fs';

const model = JSON.parse(readFileSync('model.json', 'utf8'));
const supply = { ...model.supply };
const demand = { ...model.demand };
const cells = [];
for (const from of Object.keys(supply)) {
  for (const to of Object.keys(demand)) {
    cells.push({ from, to, cost: model.cost[from][to], units: 0 });
  }
}
cells.sort((a, b) => a.cost - b.cost);
let total = 0;
for (const cell of cells) {
  const units = Math.min(supply[cell.from], demand[cell.to]);
  if (units <= 0) continue;
  cell.units = units;
  supply[cell.from] -= units;
  demand[cell.to] -= units;
  total += units * cell.cost;
}
const routes = cells
  .filter((cell) => cell.units > 0)
  .map(({ from, to, units }) => ({ from, to, units }));
console.log(JSON.stringify({ routes, cost: total }));
`,
      'figure.json': `{
  "xRange": [0, 30],
  "yRange": [0, 25],
  "series": [
    { "from": "A", "to": "X", "units": 25 },
    { "from": "A", "to": "Y", "units": 5 },
    { "from": "B", "to": "Y", "units": 20 }
  ]
}
`,
      'report.md': `# 运输问题最小成本

## 问题重述

两个产地 A、B 向两个销地 X、Y 供货，供需总量相等，求最小运费调运方案。

## 模型假设

1. 运价与运量无关，可线性叠加。
2. 不允许缺货与超额供应。
3. 运输途中无损耗。

## 符号说明

| 符号 | 含义 | 单位 |
| --- | --- | --- |
| x_ij | 产地 i 运往销地 j 的数量 | 件 |
| c_ij | 单位运价 | 元/件 |

## 模型建立与求解

目标函数与供需约束见式(1)。

min Z = Σ c_ij x_ij   式(1)

按运价从低到高依次分配，得到 A→X 25、A→Y 5、B→Y 20。图1 为调运量柱状图，表1 为运价矩阵。

## 结果检验

三组运量满足全部供应与需求约束；总运费 Z=190，与逐单核价结果一致。

## 敏感性分析

若 B→Y 运价上升超过 6，则最优方案会把 B 的货改发 X。

## 模型评价与推广

最小元素法在本例得到最优解；规模扩大时应改用位势法或运输单纯形法。

## 参考文献

[1] 运筹学教材编写组. 运筹学. 北京: 清华大学出版社.

## 附录

求解脚本 solve.mjs 与图表数据 figure.json 随报告提交。
`,
    },
    verifier: modelingVerify(`
const solved = runSolver();
close(solved.cost, 190, 1e-6, '总运费');
const units = Object.fromEntries(solved.routes.map((route) => [route.from + '->' + route.to, route.units]));
assert.equal(units['A->X'], 25, 'A→X 运量');
assert.equal(units['A->Y'], 5, 'A→Y 运量');
assert.equal(units['B->Y'], 20, 'B→Y 运量');
assert.equal(Object.keys(units).length, 3, '有效线路应为 3 条');

const figure = readJson('figure.json');
close(figure.xRange[1], 30, 1e-6, '图 x 轴上限（最大供应）');
close(figure.yRange[1], 25, 1e-6, '图 y 轴上限（最大需求）');
assert.equal(figure.series.length, 3, '图应包含 3 条线路');
const figureUnits = Object.fromEntries(figure.series.map((item) => [item.from + '->' + item.to, item.units]));
for (const key of ['A->X', 'A->Y', 'B->Y']) close(figureUnits[key], units[key], 1e-6, '图与求解结果一致 ' + key);

const text = requireSections('report.md');
numbered(text, '图', 1);
numbered(text, '表', 1);
containsNumber(text, 190, 1e-6, '总运费');
`),
  },
];
