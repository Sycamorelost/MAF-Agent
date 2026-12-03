import { describe, expect, it } from 'vitest';
import { parseDevPlan, planFenceClosed } from './useDevPlanBridge';

const fence = (obj: unknown) => '```dev-plan\n' + JSON.stringify(obj, null, 2) + '\n```';

describe('parseDevPlan', () => {
  it('解析最小合法计划', () => {
    const text = fence({
      goal: '加健康检查',
      constraints: ['不改 DB'],
      out_of_scope: ['node_modules'],
      tasks: [
        { id: 't1', title: '加路由', files: ['a.ts'], acceptance: ['200'] },
      ],
    });
    const p = parseDevPlan(text);
    expect(p?.goal).toBe('加健康检查');
    expect(p?.constraints).toEqual(['不改 DB']);
    expect(p?.out_of_scope).toEqual(['node_modules']);
    expect(p?.tasks).toHaveLength(1);
    expect(p?.tasks[0]).toMatchObject({ id: 't1', title: '加路由', files: ['a.ts'], status: 'planned' });
  });

  it('正文夹杂其他内容时仍能提取', () => {
    const text = `好的,计划如下:\n${fence({ goal: 'g', tasks: [{ title: 'x', acceptance: [] }] })}\n请确认。`;
    expect(parseDevPlan(text)?.tasks[0].title).toBe('x');
  });

  it('取最后一个合法块(允许中途修正)', () => {
    const bad = fence({ goal: '旧目标', tasks: [{ title: 'old' }] });
    const good = fence({ goal: '新目标', tasks: [{ title: 'new' }] });
    expect(parseDevPlan(bad + '\n' + good)?.goal).toBe('新目标');
  });

  it('缺 goal 返回 null', () => {
    expect(parseDevPlan(fence({ tasks: [{ title: 'x' }] }))).toBeNull();
  });

  it('tasks 为空返回 null', () => {
    expect(parseDevPlan(fence({ goal: 'g', tasks: [] }))).toBeNull();
  });

  it('任务缺 title 时整体丢弃该任务,若无剩余则 null', () => {
    expect(parseDevPlan(fence({ goal: 'g', tasks: [{ files: ['a.ts'] }] }))).toBeNull();
  });

  it('JSON 语法错误跳过该块', () => {
    const broken = '```dev-plan\n{ not json }\n```';
    const ok = fence({ goal: 'g', tasks: [{ title: 'x' }] });
    expect(parseDevPlan(broken + '\n' + ok)?.goal).toBe('g');
  });

  it('非法数组字段被忽略而不是抛错', () => {
    const p = parseDevPlan(
      fence({ goal: 'g', constraints: 'nope', tasks: [{ title: 'x', files: 123 }] }),
    );
    expect(p?.constraints).toEqual([]);
    expect(p?.tasks[0].files).toEqual([]);
  });

  it('没有计划块返回 null', () => {
    expect(parseDevPlan('普通回答,没有计划')).toBeNull();
    expect(parseDevPlan('')).toBeNull();
  });

  it('缺 id 时自动编号', () => {
    const p = parseDevPlan(fence({ goal: 'g', tasks: [{ title: 'a' }, { title: 'b' }] }));
    expect(p?.tasks.map((t) => t.id)).toEqual(['t1', 't2']);
  });
});

describe('planFenceClosed(流式闸门)', () => {
  it('围栏未闭合时返回 false,不触发解析', () => {
    const partial = '```dev-plan\n{ "goal": "g", "tasks": [';
    expect(planFenceClosed(partial)).toBe(false);
  });

  it('围栏闭合后返回 true', () => {
    expect(planFenceClosed(fence({ goal: 'g', tasks: [{ title: 'x' }] }))).toBe(true);
  });

  it('没有计划块时返回 false', () => {
    expect(planFenceClosed('普通回答')).toBe(false);
    expect(planFenceClosed('')).toBe(false);
  });

  it('大计划(200 个任务)也能判定闭合', () => {
    const big = fence({
      goal: 'g',
      tasks: Array.from({ length: 200 }, (_, i) => ({ title: `t${i}`, files: [`f${i}.ts`] })),
    });
    expect(planFenceClosed(big)).toBe(true);
    expect(parseDevPlan(big)?.tasks).toHaveLength(200);
  });

  it('闭合判定只看最后一个块:后续写到一半的新块不影响已闭合的旧块', () => {
    const text = `${fence({ goal: 'g', tasks: [{ title: 'x' }] })}\n\`\`\`dev-plan\n{ "goal":`;
    // 最后一个块没闭合 → 整体视为未闭合,等它写完
    expect(planFenceClosed(text)).toBe(false);
  });
});
