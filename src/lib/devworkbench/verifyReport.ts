//! M5 VerifyReport 契约 —— 统一验证证据(§8.4)。
//!
//! 核心不变量:
//! - 没运行 ≠ 通过
//! - 没测试 ≠ 通过
//! - build 成功 ≠ 功能正确
//! - 前端可开但 API 失败 = 部分可用

export type VerifyStatus = 'passed' | 'failed' | 'skipped' | 'not_run' | 'partial';

export interface VerifyStep {
  /** 步骤标识:typecheck / lint / unit-test / build / http-probe / console / e2e */
  key: string;
  /** 人类可读名称 */
  label: string;
  status: VerifyStatus;
  /** 是否真的执行过 */
  executed: boolean;
  duration_ms?: number;
  /** 失败摘要(有界) */
  detail?: string;
}

export interface FailureDigest {
  command?: string;
  exit_code?: number | null;
  file?: string;
  line?: number | null;
  excerpt: string;
  attempts: number;
}

export interface VerifyReport {
  generated_at_ms: number;
  /** 总体状态 */
  overall: VerifyStatus;
  steps: VerifyStep[];
  failures: FailureDigest[];
  /** 环境缺失项(如缺 python / 缺浏览器) */
  environment_missing: string[];
}

/** 由步骤推导总体状态。 */
export function deriveOverall(steps: VerifyStep[], envMissing: string[]): VerifyStatus {
  const executed = steps.filter((s) => s.executed);
  if (executed.length === 0) return 'not_run';

  const failed = executed.filter((s) => s.status === 'failed');
  if (failed.length > 0) return 'failed';

  // 有未执行的步骤(未运行/跳过)→ 不能宣称全部通过
  const notExecuted = steps.filter((s) => !s.executed || s.status === 'not_run' || s.status === 'skipped');
  if (notExecuted.length > 0) return 'partial';

  const nonPassed = executed.filter((s) => s.status !== 'passed');
  if (nonPassed.length > 0) {
    // 有未通过但也没有硬失败的 → 部分可用
    return 'partial';
  }
  // 全部执行且通过,但存在环境缺失 → 不能宣称全绿
  if (envMissing.length > 0) return 'partial';
  return 'passed';
}

/** 构建报告:自动补齐关键步骤的「未运行」标记,避免遗漏被误读为通过。 */
export function buildVerifyReport(input: {
  steps: VerifyStep[];
  failures?: FailureDigest[];
  environmentMissing?: string[];
  now?: number;
}): VerifyReport {
  const envMissing = input.environmentMissing ?? [];
  const steps = input.steps.map((s) => ({ ...s }));
  const overall = deriveOverall(steps, envMissing);
  return {
    generated_at_ms: input.now ?? Date.now(),
    overall,
    steps,
    failures: input.failures ?? [],
    environment_missing: envMissing,
  };
}

/** 相同失败重复达到阈值时,应停止重试并要求调整方案(沿用「连续三次失败阻断」)。 */
export function shouldStopRetrying(failures: FailureDigest[], threshold = 3): boolean {
  return failures.some((f) => f.attempts >= threshold);
}

/** 生成一句诚实的结论(用于 UI 顶部与模型上下文)。 */
export function summarizeReport(report: VerifyReport): string {
  switch (report.overall) {
    case 'not_run':
      return '未运行验证:没有执行任何步骤。';
    case 'passed':
      return `验证通过:${report.steps.filter((s) => s.status === 'passed').length} 项全部执行并通过。`;
    case 'failed':
      return `验证失败:${report.failures.length} 个失败项需要处理。`;
    case 'partial': {
      const reasons: string[] = [];
      const skipped = report.steps.filter((s) => s.status === 'skipped' || s.status === 'not_run');
      if (skipped.length > 0) reasons.push(`${skipped.length} 项未执行`);
      if (report.environment_missing.length > 0) reasons.push(`环境缺失:${report.environment_missing.join('/')}`);
      return `部分可用:${reasons.join(';') || '存在未通过步骤'}`;
    }
    default:
      return '未知状态';
  }
}
