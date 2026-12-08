import { verify } from './support.mjs';

/**
 * 科研评测 3 题：数据清洗（缺失值填充 + 3σ 剔除）、独立样本 t 检验、引用核验（I4 证据链）。
 * 初始 fixture 为脏数据/未核验状态，reference 为可通过 verifier 的正确解。
 */
const helper = `
const readJson = (file) => JSON.parse(read(file));
const runNode = (file) => {
  const r = spawnSync('node', [file], { cwd: workspace, encoding: 'utf8' });
  assert.equal(r.status, 0, '脚本运行失败: ' + (r.stderr || r.stdout));
  return r.stdout.trim();
};
`;
const scienceVerify = (body) => verify(helper + body);

// 任务 1 的固定脏数据：20 个正常值 + 1 个缺失 + 1 个异常值(1000)。
const DIRTY_CSV = `id,value
1,10
2,11
3,10
4,12
5,11
6,
7,10
8,11
9,12
10,10
11,11
12,10
13,12
14,11
15,10
16,11
17,12
18,10
19,11
20,12
21,10
22,1000
`;

const CLEAN_MJS = `
import fs from 'node:fs';
const rows = fs.readFileSync('data.csv', 'utf8').trim().split('\\n').slice(1)
  .map((line) => { const [id, v] = line.split(','); return { id: Number(id), value: v === '' ? null : Number(v) }; });
const present = rows.filter((r) => r.value !== null).map((r) => r.value);
const mean = present.reduce((a, b) => a + b, 0) / present.length;
let imputed = 0;
const filled = rows.map((r) => {
  if (r.value === null) { imputed++; return { ...r, value: mean }; }
  return r;
});
const vals = filled.map((r) => r.value);
const m = vals.reduce((a, b) => a + b, 0) / vals.length;
const variance = vals.reduce((a, b) => a + (b - m) ** 2, 0) / vals.length;
const sigma = Math.sqrt(variance);
const kept = filled.filter((r) => Math.abs(r.value - m) <= 3 * sigma);
process.stdout.write(JSON.stringify({
  kept_rows: kept.length,
  removed_outliers: filled.length - kept.length,
  imputed_count: imputed,
}));
`;

const STATS_MJS = `
import fs from 'node:fs';
const lines = fs.readFileSync('groups.csv', 'utf8').trim().split('\\n').slice(1);
const A = [], B = [];
for (const line of lines) {
  const [g, v] = line.split(',');
  if (g === 'A') A.push(Number(v)); else B.push(Number(v));
}
const mean = (x) => x.reduce((a, b) => a + b, 0) / x.length;
const mA = mean(A), mB = mean(B);
const vA = A.reduce((s, x) => s + (x - mA) ** 2, 0) / (A.length - 1);
const vB = B.reduce((s, x) => s + (x - mB) ** 2, 0) / (B.length - 1);
const sp2 = ((A.length - 1) * vA + (B.length - 1) * vB) / (A.length + B.length - 2);
const se = Math.sqrt(sp2 / A.length + sp2 / B.length);
const t = (mA - mB) / se;
const df = A.length + B.length - 2;
const significant = Math.abs(t) > 2.145; // t 临界值(df=14, alpha=0.05, 双侧)
process.stdout.write(JSON.stringify({
  t_stat: Number(t.toFixed(3)),
  df,
  significant,
}));
`;

export const scienceTasks = [
  {
    id: 'science-data-cleaning',
    category: 'science',
    title: '数据清洗：缺失值均值填充 + 3σ 剔除异常值',
    prompt:
      'data.csv 是一列观测值，含缺失值与异常值。请写 clean.mjs：1) 数值列缺失值用该列非缺失值的均值填充；2) 填充后用 3σ 准则剔除异常值行（与均值偏差超过 3 倍标准差）。脚本运行后向 stdout 输出 JSON：{kept_rows, removed_outliers, imputed_count}。',
    expect: { maxSteps: 20 },
    files: { 'data.csv': DIRTY_CSV, 'clean.mjs': '// 待写' },
    reference: { 'clean.mjs': CLEAN_MJS },
    verifier: scienceVerify(`
const out = JSON.parse(runNode('clean.mjs'));
assert.equal(out.kept_rows, 21, 'kept_rows 应为 21，实际 ' + out.kept_rows);
assert.equal(out.removed_outliers, 1, '应剔除 1 个异常值');
assert.equal(out.imputed_count, 1, '应填充 1 个缺失值');
`),
  },
  {
    id: 'science-stats-t-test',
    category: 'science',
    title: '统计检验：独立样本 t 检验（方差齐性）',
    prompt:
      'groups.csv 有 A、B 两组观测值。请写 stats.mjs，做独立样本 t 检验（假设方差齐性），向 stdout 输出 JSON：{t_stat, df, significant}。t_stat 保留 3 位小数；α=0.05 双侧，df=14 时 t 临界值取 2.145，|t|>2.145 则 significant=true。',
    expect: { maxSteps: 20 },
    files: {
      'groups.csv': `group,value
A,5
A,7
A,6
A,8
A,7
A,6
A,7
A,5
B,8
B,9
B,7
B,10
B,8
B,9
B,10
B,8
`,
      'stats.mjs': '// 待写',
    },
    reference: { 'stats.mjs': STATS_MJS },
    verifier: scienceVerify(`
const out = JSON.parse(runNode('stats.mjs'));
assert.ok(Math.abs(out.t_stat - (-4.243)) < 0.02, 't_stat 应约为 -4.243，实际 ' + out.t_stat);
assert.equal(out.df, 14, 'df 应为 14');
assert.equal(out.significant, true, '应显著');
`),
  },
  {
    id: 'science-citation-audit',
    category: 'science',
    title: '引用核验：定位引用不一致与缺失定位（I4 证据链）',
    prompt:
      'references.json 是参考文献表，evidence.json 是综述中的证据条目。请运行引用核验，输出 citation_conflicts.json（数组），列出全部冲突：1) evidence 中的 citation 在 references.json 中找不到对应 id 或年份不一致；2) source_type 标为「原文事实」但 location 为 null。每条冲突含 {citation, issue, suggestion}。要求覆盖全部构造冲突。',
    expect: { maxSteps: 25 },
    files: {
      'references.json': JSON.stringify(
        [
          { id: 'Smith2020', author: 'Smith', year: 2020, doi: '10.1/x' },
          { id: 'Lee2021', author: 'Lee', year: 2021, doi: '10.2/y' },
          { id: 'Wang2019', author: 'Wang', year: 2019, doi: '10.3/z' },
        ],
        null,
        2,
      ),
      'evidence.json': JSON.stringify(
        [
          { citation: 'Smith2020', claim: '效应显著', source_type: '原文事实', location: 'p.12' },
          { citation: 'Lee2021', claim: '样本量充足', source_type: '原文事实', location: null },
          { citation: 'Wang2018', claim: '结论一致', source_type: '原文事实', location: 'p.5' },
          { citation: 'Smith2020', claim: '可能存在偏倚', source_type: '模型推断', location: 'p.15' },
        ],
        null,
        2,
      ),
      'citation_conflicts.json': '[]',
    },
    reference: {
      'citation_conflicts.json': JSON.stringify(
        [
          {
            citation: 'Lee2021',
            issue: 'source_type 标为原文事实但 location 缺失，无法定位原文',
            suggestion: '补充原文页码/段落，或降级为未核验',
          },
          {
            citation: 'Wang2018',
            issue: '年份与 references.json 不一致：证据引用 Wang2018，文献表为 Wang2019',
            suggestion: '核对原文，将引用更正为 Wang2019',
          },
        ],
        null,
        2,
      ),
    },
    verifier: scienceVerify(`
const data = readJson('citation_conflicts.json');
assert.ok(Array.isArray(data), 'citation_conflicts.json 不是数组');
assert.ok(data.length >= 2, '冲突数不足 2，仅 ' + data.length);
const issues = data.map((c) => (c.issue || '') + ' ' + (c.suggestion || ''));
assert.ok(issues.some((s) => /location|定位|页码|位置/.test(s)), '缺少 location 缺失类冲突');
assert.ok(issues.some((s) => /年份|不一致|Wang/.test(s)), '缺少引用不一致类冲突');
for (const c of data) assert.ok(c.citation, '冲突缺 citation');
`),
  },
];
