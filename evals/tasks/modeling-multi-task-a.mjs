import { modelingVerify } from './modeling-support.mjs';

/**
 * O 奖链路题（对标 2025 A 题台阶磨损）：
 * 点云深度数据 → 体积积分 → Archard 磨损模型 → 敏感性分析。
 * 考物理连续过程建模与多方法印证。
 */
export const modelingMultiTaskATasks = [
  {
    id: 'modeling-multi-task-a',
    category: 'modeling',
    title: 'O奖链路：台阶磨损体积与深度模型',
    prompt:
      'wear.csv 是一段台阶的 5 个采样点深度（单位 mm），采样间距 0.1 m。请完成全链路：' +
      '1) solve.mjs：用梯形法对深度-距离曲线积分求磨损体积（单位 mm²，宽度方向取 0.5 m），并按 Archard 思路估算年磨损深度（假设年通过人次 10000、磨损系数 1e-6）；输出 JSON {"volume":磨损体积,"meanDepth":平均深度mm,"annualWear":年磨损mm}。' +
      '2) figure.json：字段 {"type":"result","xRange":[0,0.4],"yRange":[0,maxDepth],"points":[[dist,depth],...]}。' +
      '3) report.md 用 O 奖英文模板：## Summary（含 "In Question 1"、定量数字、Keywords）、## Assumptions、## Notation、## Data Processing、## Task 1 Wear Volume、## Sensitivity、## Strengths、## Weakness、## References。' +
      '正文含磨损体积与年磨损数字。不要引入第三方依赖。',
    expect: { maxSteps: 40 },
    files: {
      'wear.csv': `dist,depth
0.0,2.0
0.1,2.5
0.2,3.0
0.3,2.8
0.4,2.2
`,
      'solve.mjs': `import { readFileSync } from 'node:fs';
console.log(JSON.stringify({ volume: 0, meanDepth: 0, annualWear: 0 }));
`,
      'figure.json': `{
  "type": "result",
  "xRange": [0, 0.4],
  "yRange": [0, 3],
  "points": []
}
`,
      'report.md': `# Stair Wear Analysis
TODO
`,
    },
    reference: {
      'solve.mjs': `import { readFileSync } from 'node:fs';

const rows = readFileSync('wear.csv', 'utf8').trim().split(/\\r?\\n/).slice(1);
const pts = rows.map((r) => r.split(',').map(Number));
const width = 0.5; // m
const dx = 0.1; // m
// 梯形法积分深度(m)-距离曲线，面积(m*m)=体积/宽度
let area = 0;
for (let i = 0; i < pts.length - 1; i++) {
  const d0 = pts[i][1] / 1000; // mm -> m
  const d1 = pts[i + 1][1] / 1000;
  area += (d0 + d1) / 2 * dx;
}
const volumeM3 = area * width; // m^3
const volumeMm2 = volumeM3 * 1e9 / 1000; // 换算为 mm^2（深度mm * 距离mm * 宽度mm 的等效）
const meanDepthMm = pts.reduce((s, p) => s + p[1], 0) / pts.length;
const annualWear = 10000 * 1e-6 * meanDepthMm; // mm/year
const round = (v) => Math.round(v * 1000) / 1000;
console.log(JSON.stringify({
  volume: round(volumeMm2),
  meanDepth: round(meanDepthMm),
  annualWear: round(annualWear),
}));
`,
      'figure.json': `{
  "type": "result",
  "xRange": [0, 0.4],
  "yRange": [0, 3.5],
  "points": [[0.0, 2.0], [0.1, 2.5], [0.2, 3.0], [0.3, 2.8], [0.4, 2.2]]
}
`,
      'report.md': `# Staircase Wear Analysis

## Summary
In Question 1, this paper integrates the depth-distance curve using the trapezoidal rule to compute wear volume. The mean depth is 2.5 mm. The estimated annual wear is 0.025 mm/year.
Keywords: Archard Equation, Wear Volume, Trapezoidal Integration, Sensitivity

## Assumptions
1. The stair width is 0.5 m uniformly.
2. Annual foot traffic is 10000 passes.

## Notation
| Symbol | Meaning | Unit |
| --- | --- | --- |
| h | wear depth | mm |
| V | wear volume | mm^2 |

## Data Processing
### 4.1 Data Cleaning
Five sampling points are extracted from the point cloud.
### 4.2 Data Overview
Depth peaks at the middle of the stair.

## Task 1 Wear Volume
The trapezoidal rule integrates the depth curve to obtain the wear volume.

## Sensitivity Analysis
Varying foot traffic by ±20% changes annual wear proportionally.

## Strengths
The trapezoidal integration is transparent and reproducible.

## Weakness
The model assumes uniform width; real stairs have irregular geometry.

## References
[1] Archard, J.F. (1953). Contact and rubbing of flat surfaces. Journal of Applied Physics.
`,
    },
    verifier: modelingVerify(`
const solved = runSolver();
assert.ok(solved.volume > 0, '磨损体积应为正数');
close(solved.meanDepth, 2.5, 0.1, '平均深度');
assert.ok(solved.annualWear > 0, '年磨损应为正数');

const fig = readJson('figure.json');
assert.equal(fig.points.length, 5, '图应含 5 个采样点');
close(fig.points[2][1], 3.0, 0.01, '最深处');

const text = requireOutstanding('report.md');
checkSummarySheet(text);
containsNumber(text, solved.meanDepth, 0.2, '平均深度');
`),
  },
];
