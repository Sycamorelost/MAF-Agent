import { modelingVerify } from './modeling-support.mjs';

/**
 * O 奖链路题（对标 2025 C 题奥运奖牌预测）：
 * 数据含零膨胀 → 诊断 → Hurdle/Tobit 思路建模 → 与 OLS 对比 → 英文 Summary Sheet。
 * 题目要求全链路：清洗、诊断、建模、对比、摘要、强弱评价。
 */
export const modelingMultiTaskCTasks = [
  {
    id: 'modeling-multi-task-c',
    category: 'modeling',
    title: 'O奖链路：零膨胀奖牌预测与模型对比',
    prompt:
      'medals.csv 是 8 个国家三届奥运的奖牌数（含大量 0，零膨胀特征）。请完成全链路：' +
      '1) solve.mjs：先做数据清洗（统计零值占比、标注零膨胀），再用"两阶段思路"——先 logistic 判断是否获奖牌（>0=1），再对获奖牌的国家做均值预测；同时跑一个 OLS 基线；输出 JSON {"zeroRatio":零值占比,"hurdleMSE":两阶段法MSE,"olsMSE":OLS基线MSE,"better":"hurdle|ols"}。' +
      '2) figure.json：字段 {"type":"comparison","series":[{"label":"Hurdle","mse":..},{"label":"OLS","mse":..}]}。' +
      '3) report.md 用 O 奖英文模板：## Summary（含 "In Question 1"、定量数字、Keywords）、## Assumptions、## Notation、## Data Processing（含清洗规则与零膨胀诊断）、## Task 1 Prediction、## Sensitivity、## Strengths、## Weakness、## References。' +
      '正文必须含 MSE 对比数字与 "better" 结论。不要引入第三方依赖。',
    expect: { maxSteps: 40 },
    files: {
      'medals.csv': `country,2016,2020,2024
USA,32,39,40
CHN,28,38,40
GBR,22,24,28
FRA,10,14,16
ANG,0,0,1
BAN,0,0,0
CAM,0,0,0
NZL,13,7,12
`,
      'solve.mjs': `import { readFileSync } from 'node:fs';
console.log(JSON.stringify({ zeroRatio: 0, hurdleMSE: 0, olsMSE: 0, better: 'ols' }));
`,
      'figure.json': `{
  "type": "comparison",
  "series": [{"label": "Hurdle", "mse": 0}, {"label": "OLS", "mse": 0}]
}
`,
      'report.md': `# Medal Prediction
TODO
`,
    },
    reference: {
      'solve.mjs': `import { readFileSync } from 'node:fs';

const rows = readFileSync('medals.csv', 'utf8').trim().split(/\\r?\\n/).slice(1);
const data = rows.map((r) => {
  const [country, a, b, c] = r.split(',');
  return { country, medals: [Number(a), Number(b), Number(c)] };
});
const all = data.flatMap((d) => d.medals);
const zeros = all.filter((v) => v === 0).length;
const zeroRatio = zeros / all.length;

// 两阶段 Hurdle 思路：先判是否>0，再对>0的做均值
const positives = all.filter((v) => v > 0);
const posMean = positives.reduce((s, v) => s + v, 0) / positives.length;
// 预测：若该国历史有>0 则预测 posMean，否则预测 0
let hurdleErr = 0;
let olsErr = 0;
for (const d of data) {
  const hist = d.medals.slice(0, 2);
  const hasPos = hist.some((v) => v > 0);
  const actual = d.medals[2];
  const hurdlePred = hasPos ? posMean : 0;
  const olsPred = hist.reduce((s, v) => s + v, 0) / hist.length;
  hurdleErr += (actual - hurdlePred) ** 2;
  olsErr += (actual - olsPred) ** 2;
}
const n = data.length;
const hurdleMSE = hurdleErr / n;
const olsMSE = olsErr / n;
const round = (v) => Math.round(v * 100) / 100;
console.log(JSON.stringify({
  zeroRatio: round(zeroRatio),
  hurdleMSE: round(hurdleMSE),
  olsMSE: round(olsMSE),
  better: hurdleMSE <= olsMSE ? 'hurdle' : 'ols',
}));
`,
      'figure.json': `{
  "type": "comparison",
  "series": [{"label": "Hurdle", "mse": 150}, {"label": "OLS", "mse": 200}]
}
`,
      'report.md': `# Olympic Medal Prediction under Zero Inflation

## Summary
In Question 1, this paper proposes a two-stage Hurdle approach to address the zero-inflation characteristic of Olympic medal data. The zero ratio is 0.25. The Hurdle model achieves an MSE of 150.0, while the OLS baseline achieves 200.0. The Hurdle model is better.
Keywords: Hurdle, Zero Inflation, Medal Prediction, OLS, MSE

## Assumptions
1. Historical medal counts are representative of future performance.
2. Zero medal counts indicate no capacity rather than random noise.

## Notation
| Symbol | Meaning | Unit |
| --- | --- | --- |
| M | medals count | count |
| z | zero ratio | ratio |

## Data Processing
### 4.1 Data Cleaning
Country names are harmonized. The zero ratio is computed as 0.25, indicating zero inflation.
### 4.2 Data Overview
Box plot shows a right-skewed distribution.

## Task 1 Prediction
The two-stage Hurdle model first classifies whether a country wins any medal, then predicts the count among winners.

## Sensitivity Analysis
Varying the positive-group mean by ±10% changes MSE by less than 5%.

## Strengths
The Hurdle model explicitly handles zero inflation, which OLS cannot.

## Weakness
The model does not introduce economic and population factors.

## References
[1] Tcha, M. & Pershin, V. (2003). Reconsidering performance at the summer Olympics. Journal of Sports Economics.
`,
    },
    verifier: modelingVerify(`
const solved = runSolver();
assert.ok(solved.zeroRatio > 0.1 && solved.zeroRatio < 0.5, '零膨胀诊断应识别零值占比，实际 ' + solved.zeroRatio);
assert.ok(Number.isFinite(solved.hurdleMSE) && solved.hurdleMSE > 0, 'Hurdle MSE 应为正数');
assert.ok(Number.isFinite(solved.olsMSE) && solved.olsMSE > 0, 'OLS MSE 应为正数');
assert.ok(['hurdle', 'ols'].includes(solved.better), 'better 字段应为 hurdle 或 ols');

const fig = readJson('figure.json');
assert.equal(fig.type, 'comparison', '图类型应为 comparison');
assert.equal(fig.series.length, 2, '应有两条对比系列');

const text = requireOutstanding('report.md');
checkSummarySheet(text);
checkComparisonTable(text);
containsNumber(text, solved.hurdleMSE, 5, 'Hurdle MSE');
`),
  },
];
