// @vitest-environment node
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { PlanPanel } from './PlanPanel';

describe('PlanPanel', () => {
  it('无计划时渲染空状态提示', () => {
    const html = renderToStaticMarkup(<PlanPanel />);
    expect(html).toContain('plan-panel');
    expect(html).toContain('暂无计划');
    expect(html).toContain('基线');
  });
});
