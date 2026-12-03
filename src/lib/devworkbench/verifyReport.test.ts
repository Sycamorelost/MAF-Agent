import { describe, expect, it } from 'vitest';
import {
  buildVerifyReport,
  deriveOverall,
  shouldStopRetrying,
  summarizeReport,
  type VerifyStep,
} from './verifyReport';

const step = (key: string, status: VerifyStep['status'], executed = true): VerifyStep => ({
  key,
  label: key,
  status,
  executed,
});

describe('deriveOverall', () => {
  it('全部未执行 → not_run(不能算通过)', () => {
    expect(deriveOverall([step('build', 'not_run', false)], [])).toBe('not_run');
  });

  it('任一步骤失败 → failed', () => {
    expect(deriveOverall([step('build', 'passed'), step('test', 'failed')], [])).toBe('failed');
  });

  it('全部通过且无环境缺失 → passed', () => {
    expect(deriveOverall([step('build', 'passed'), step('test', 'passed')], [])).toBe('passed');
  });

  it('全部通过但有环境缺失 → partial(不能宣称全绿)', () => {
    expect(deriveOverall([step('build', 'passed')], ['python'])).toBe('partial');
  });

  it('存在 skipped → partial', () => {
    expect(deriveOverall([step('build', 'passed'), step('e2e', 'skipped', false)], [])).toBe('partial');
  });

  it('空步骤 → not_run', () => {
    expect(deriveOverall([], [])).toBe('not_run');
  });
});

describe('buildVerifyReport', () => {
  it('推导顺序与总体状态一致', () => {
    const r = buildVerifyReport({
      steps: [step('build', 'passed'), step('test', 'partial')],
      now: 123,
    });
    expect(r.overall).toBe('partial');
    expect(r.generated_at_ms).toBe(123);
  });

  it('不修改输入步骤(返回副本)', () => {
    const s = step('build', 'passed');
    buildVerifyReport({ steps: [s] });
    expect(s.status).toBe('passed');
  });

  it('失败摘要原样保留', () => {
    const r = buildVerifyReport({
      steps: [step('test', 'failed')],
      failures: [{ excerpt: 'TypeError', attempts: 1 }],
    });
    expect(r.failures).toHaveLength(1);
    expect(r.overall).toBe('failed');
  });
});

describe('shouldStopRetrying', () => {
  it('达到 3 次阻断', () => {
    expect(shouldStopRetrying([{ excerpt: 'x', attempts: 3 }])).toBe(true);
  });

  it('2 次不阻断', () => {
    expect(shouldStopRetrying([{ excerpt: 'x', attempts: 2 }])).toBe(false);
  });
});

describe('summarizeReport', () => {
  it('未运行时明确说明', () => {
    const r = buildVerifyReport({ steps: [], now: 0 });
    expect(summarizeReport(r)).toContain('未运行');
  });

  it('部分可用时列出环境缺失', () => {
    const r = buildVerifyReport({ steps: [step('build', 'passed')], environmentMissing: ['browser'] });
    expect(summarizeReport(r)).toContain('部分可用');
    expect(summarizeReport(r)).toContain('browser');
  });

  it('失败时给出失败项数量', () => {
    const r = buildVerifyReport({
      steps: [step('test', 'failed')],
      failures: [{ excerpt: 'e', attempts: 1 }],
    });
    expect(summarizeReport(r)).toContain('验证失败');
  });
});
