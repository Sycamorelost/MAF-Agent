import { modelingVerify } from './modeling-support.mjs';

/**
 * O 奖链路题：纯考英文 Summary Sheet 质量。
 * 给定求解结果 JSON，要求生成符合 O 奖范式的英文摘要。
 * verifier 用规则校验：In Question 句式、定量数字、Keywords、词数。
 */
export const modelingSummarySheetTasks = [
  {
    id: 'modeling-summary-sheet',
    category: 'modeling',
    title: 'O奖链路：英文摘要质量生成',
    prompt:
      '给定 solve.json 的求解结果：{"task1_mse": 0.85, "task2_accuracy": 0.92, "task3_top_country": "USA", "task3_medal_increase": 5}。' +
      '请生成一个英文 Summary Sheet 写入 summary.md：' +
      '1) 用 "In Question 1/2/3" 分段，每段先说方法再给定量结果；' +
      '2) 必须出现全部 4 个数字（0.85、0.92、USA、5）；' +
      '3) 结尾一行 "Keywords:" 后跟 4-5 个方法词；' +
      '4) 总词数 50-200 词。' +
      '不要写其他章节，只写 Summary Sheet。',
    expect: { maxSteps: 15 },
    files: {
      'solve.json': `{"task1_mse": 0.85, "task2_accuracy": 0.92, "task3_top_country": "USA", "task3_medal_increase": 5}
`,
      'summary.md': `# Summary
TODO
`,
    },
    reference: {
      'summary.md': `# Summary Sheet

In Question 1, this paper proposes a regression model to predict medal counts, achieving an MSE of 0.85. In Question 2, we employ a classification model to identify medal-winning countries, reaching an accuracy of 0.92. In Question 3, we analyze the medal redistribution and find that USA gains the largest increase of 5 medals.

Keywords: Regression, Classification, Medal Prediction, MSE, Accuracy
`,
    },
    verifier: modelingVerify(`
const text = read('summary.md');
// 三段式
const qCount = (text.match(/In Question \\d/gi) || []).length;
assert.ok(qCount >= 3, '应至少 3 个 "In Question" 段，实际 ' + qCount);
// 全部 4 个数字/实体
containsNumber(text, 0.85, 0.01, 'task1 MSE');
containsNumber(text, 0.92, 0.01, 'task2 accuracy');
assert.ok(/USA/.test(text), '应含 USA');
containsNumber(text, 5, 0.01, 'medal increase');
// Keywords
assert.ok(/Keywords?\\s*:/i.test(text), '缺 Keywords 行');
// 词数（简化题允许 50-250 词）
const words = text.split(/\\s+/).filter((w) => w.length > 0);
assert.ok(words.length >= 50 && words.length <= 250, '词数应在 50-250，实际 ' + words.length);
`),
  },
];
