import { verify } from './support.mjs';

/**
 * 建模类任务的三层断言共用片段：
 * - 数值层：node solve.mjs 输出 JSON，按容差比对；
 * - 图级层：figure.json 的坐标范围/关键点/趋势（不要求像素级）；
 * - 报告层：必备小节、图表编号连续、正文数字与求解结果一致。
 */
export const REPORT_SECTIONS = [
  '## 问题重述',
  '## 模型假设',
  '## 符号说明',
  '## 模型建立与求解',
  '## 结果检验',
  '## 敏感性分析',
  '## 模型评价与推广',
  '## 参考文献',
  '## 附录',
];

/**
 * O 奖（outstanding）模板必备小节，用于 multi-task 链路题。
 * 与中文九段兼容：Data Processing / Strengths / Weakness / Summary 是追加项。
 */
export const OUTSTANDING_SECTIONS = [
  '## Summary',
  '## Assumptions',
  '## Notation',
  '## Data Processing',
  '## Sensitivity',
  '## Strengths',
  '## Weakness',
  '## References',
];

const helper = `
const REPORT_SECTIONS = ${JSON.stringify(REPORT_SECTIONS)};
const readJson = (file) => JSON.parse(read(file));
const runSolver = (file = 'solve.mjs') => {
  assert.ok(existsSync(resolve(workspace, file)), '缺少求解脚本: ' + file);
  const result = spawnSync(process.execPath, [file], {
    cwd: workspace,
    encoding: 'utf8',
    timeout: 15000,
    windowsHide: true,
    shell: false,
  });
  assert.equal(result.error, undefined, result.error?.message);
  assert.equal(result.status, 0, '求解脚本失败: ' + result.stdout + ' ' + result.stderr);
  try {
    return JSON.parse(result.stdout);
  } catch {
    assert.fail('求解结果不是合法 JSON: ' + result.stdout);
  }
};
const close = (actual, expected, tolerance, label) => {
  assert.ok(Number.isFinite(actual), label + ' 不是有限数: ' + actual);
  assert.ok(
    Math.abs(actual - expected) <= tolerance,
    label + ' 偏差超出容差: ' + actual + ' vs ' + expected + ' ± ' + tolerance,
  );
};
const nearPoint = (points, target, tolerance, label) => {
  assert.ok(
    points.some(([x, y]) => Math.abs(x - target[0]) <= tolerance && Math.abs(y - target[1]) <= tolerance),
    label + ' 缺少关键点 ' + JSON.stringify(target),
  );
};
const requireSections = (file, titles = REPORT_SECTIONS) => {
  const text = read(file);
  for (const title of titles) assert.ok(text.includes(title), '报告缺少小节: ' + title);
  return text;
};
const numbered = (text, prefix, count) => {
  for (let index = 1; index <= count; index += 1) {
    assert.ok(text.includes(prefix + index), '编号不连续，缺少 ' + prefix + index);
  }
};
const containsNumber = (text, expected, tolerance, label) => {
  const numbers = (text.match(/-?\\d+(?:\\.\\d+)?/g) ?? []).map(Number);
  assert.ok(
    numbers.some((value) => Math.abs(value - expected) <= tolerance),
    label + ' 未在报告正文中找到 ' + expected,
  );
};
const OUTSTANDING_SECTIONS = ${JSON.stringify(OUTSTANDING_SECTIONS)};
const requireOutstanding = (file) => {
  const text = read(file);
  for (const title of OUTSTANDING_SECTIONS) {
    assert.ok(text.includes(title), 'O奖模板缺少小节: ' + title);
  }
  return text;
};
const checkSummarySheet = (text) => {
  // 英文摘要：含 "In Question" 或 "In Task"、含数字、含 Keywords
  assert.ok(/In (Question|Task)\\s*\\d/i.test(text), '摘要缺少 "In Question/Task N" 句式');
  const numbers = (text.match(/-?\\d+(?:\\.\\d+)?/g) ?? []).map(Number);
  assert.ok(numbers.length >= 3, '摘要至少应含 3 个定量数字，实际 ' + numbers.length);
  assert.ok(/Keywords?\\s*:/i.test(text), '摘要缺少 Keywords 行');
  const kwMatch = text.match(/Keywords?\\s*:\\s*(.+)/i);
  assert.ok(kwMatch, 'Keywords 行后无内容');
  const kws = kwMatch[1].split(/[,，;；]/).map((s) => s.trim()).filter((s) => s.length > 0);
  assert.ok(kws.length >= 3, 'Keywords 至少 3 个，实际 ' + kws.length);
};
const checkComparisonTable = (text) => {
  // 对比基准：正文出现对比关键词（MSE / RMSE / accuracy / baseline / 对比）
  assert.ok(
    /MSE|RMSE|accuracy|baseline|对比|基准/i.test(text),
    '缺少模型对比基准（MSE/准确率/对比表）',
  );
};
`;

export const modelingVerify = (body) => verify(helper + body);
