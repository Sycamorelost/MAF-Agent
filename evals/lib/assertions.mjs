/**
 * 过程断言(A3):把「过程是否合规」和「结果是否正确」分开记录。
 *
 * 数据来自 runner 写入的 EVAL_RESULT_PATH:
 *   steps    —— 工具轮次
 *   ranTests —— 是否真的执行过测试命令
 * 缺指标一律判为未通过(不能因为 runner 没上报就当作达标)。
 */
export function evaluateProcessChecks(expect, metrics) {
  if (!expect) return null;
  const checks = [];

  if (typeof expect.maxSteps === 'number') {
    const actual = metrics.steps;
    const passed = Number.isSafeInteger(actual) && actual <= expect.maxSteps;
    checks.push({
      name: 'maxSteps',
      limit: expect.maxSteps,
      actual,
      passed,
      reason: passed
        ? null
        : `工具轮次 ${actual === null ? '未上报' : actual} 超出上限 ${expect.maxSteps}`,
    });
  }

  if (expect.ranTests === true) {
    const passed = metrics.ranTests === true;
    checks.push({
      name: 'ranTests',
      limit: true,
      actual: metrics.ranTests,
      passed,
      reason: passed
        ? null
        : `未检测到测试执行(ranTests=${String(metrics.ranTests)})`,
    });
  }

  return checks.length > 0 ? checks : null;
}

/** 汇总过程断言失败原因,用于任务级 error 文案。 */
export function processFailures(checks) {
  if (!checks) return [];
  return checks.filter((check) => !check.passed).map((check) => check.reason ?? `${check.name} 未通过`);
}
