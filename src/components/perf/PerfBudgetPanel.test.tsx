// @vitest-environment node
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { PerfBudgetPanel } from './PerfBudgetPanel';

describe('PerfBudgetPanel', () => {
  it('渲染预算列表与摘要,不抛错', () => {
    const html = renderToStaticMarkup(<PerfBudgetPanel />);
    expect(html).toContain('perf-panel');
    expect(html).toContain('预算');
    expect(html).toContain('刷新');
  });

  it('展示所有 §9.2 预算项', () => {
    const html = renderToStaticMarkup(<PerfBudgetPanel />);
    expect(html).toContain('预览操作反馈');
    expect(html).toContain('已缓存文本/图片首预览');
    expect(html).toContain('终端输入回显');
    expect(html).toContain('面板收起/展开');
  });

  it('无样本的观测指标也可见,但不算预算通过', () => {
    const html = renderToStaticMarkup(<PerfBudgetPanel />);
    expect(html).toContain('观测指标(无预算)');
    expect(html).toContain('未缓存首预览');
    expect(html).toContain('无样本');
  });
});
