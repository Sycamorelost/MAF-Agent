import fc from 'fast-check';
import { describe, expect, it } from 'vitest';
import { MAX_QUERIES, planSearch, planSearchQueries } from './searchPlan';

/** 小型回归集(P1-3):覆盖概念辨析型选择题、判定型选择题、事实题、英文题、普通提问。 */
const MCQ = `在通信系统中，采用预编码与相关编码时，若相邻码元进行模2加，则差错传播会（ ）。
A. 增大
B. 减小
C. 不变
D. 无法确定`;

const INLINE_MCQ =
  '以下关于TCP与UDP的说法，不正确的是（ ）A. TCP 可靠 B. UDP 不可靠 C. 两者都面向连接 D. 都不对';

describe('planSearch(P0-1 查询规划)', () => {
  it('选择题:剥离选项与「答案」字样,按概念生成检索式', () => {
    const plan = planSearch(MCQ);
    // 选项整行不得进入检索式
    for (const q of plan.queries) {
      expect(q).not.toMatch(/无法确定|不变量|增大/);
    }
    expect(plan.queries.length).toBeGreaterThanOrEqual(2);
    expect(plan.queries.length).toBeLessThanOrEqual(MAX_QUERIES);
    expect(plan.queries.some((q) => q.includes('预编码') && q.includes('定义'))).toBe(true);
    expect(plan.queries.some((q) => q.includes('相关编码'))).toBe(true);
    expect(plan.concepts).toContain('预编码');
    expect(plan.concepts).toContain('相关编码');
  });

  it('行内选项同样被剥离,反向要求进入约束', () => {
    const plan = planSearch(INLINE_MCQ);
    for (const q of plan.queries) {
      expect(q).not.toMatch(/不可靠|面向连接|都不对/);
      expect(q).not.toMatch(/不正确/);
    }
    expect(plan.concepts).toContain('TCP');
    expect(plan.concepts).toContain('UDP');
    expect(plan.constraints.join()).toContain('反向核对');
  });

  it('任何检索式都不得包含「答案/选什么/解析」', () => {
    for (const text of [MCQ, INLINE_MCQ, '请给出正确答案和解析：以下哪些说法正确？A. 甲 B. 乙']) {
      for (const q of planSearchQueries(text)) {
        expect(q).not.toMatch(/答案|解析|选什么/);
      }
    }
  });

  it('英文问题:去掉疑问词,保留术语', () => {
    const plan = planSearch('What is the difference between TCP and UDP?');
    expect(plan.concepts).toEqual(expect.arrayContaining(['TCP', 'UDP']));
    expect(plan.queries[0]).toBe('TCP 定义 原理');
    expect(plan.queries.join(' ')).not.toMatch(/difference|What/);
  });

  it('事实题:抽不出概念时退回清洗后的题干', () => {
    const plan = planSearch('2024年诺贝尔物理学奖授予了谁？');
    expect(plan.queries.length).toBe(1);
    expect(plan.queries[0]).toContain('诺贝尔物理学奖');
    expect(plan.queries[0]).not.toContain('？');
  });

  it('「什么是 X」只保留术语本身', () => {
    const plan = planSearch('什么是HTTP协议？');
    expect(plan.concepts[0]).toBe('HTTP协议');
    expect(plan.queries[0]).toBe('HTTP协议 定义 原理');
  });

  it('单选/多选要求被识别为约束', () => {
    expect(planSearch('多选题：下列属于……的是').constraints.join()).toContain('多选');
    expect(planSearch('单选题：下列说法正确的是').constraints.join()).toContain('单选');
  });

  it('空输入不产生检索式', () => {
    expect(planSearch('').queries).toEqual([]);
    expect(planSearch('   ').queries).toEqual([]);
  });

  it('检索式去重且不超过上限', () => {
    const queries = planSearchQueries('预编码 预编码 预编码 定义');
    expect(new Set(queries).size).toBe(queries.length);
    expect(queries.length).toBeLessThanOrEqual(MAX_QUERIES);
  });

  it('代码块/普通提问不会生成「答案类」查询', () => {
    const queries = planSearchQueries('帮我总结这份文档的主要结论');
    expect(queries.length).toBeGreaterThan(0);
    expect(queries.join(' ')).not.toMatch(/答案|解析/);
  });
});

describe('planSearch 属性测试(P1-2)', () => {
  it('任意文本:检索式条数有界、去重、规范化且不含答案导向词', () => {
    fc.assert(
      fc.property(fc.string({ maxLength: 240 }), (text) => {
        const plan = planSearch(text);
        expect(plan.queries).toEqual(planSearchQueries(text));
        expect(plan.queries.length).toBeLessThanOrEqual(MAX_QUERIES);
        expect(new Set(plan.queries).size).toBe(plan.queries.length);
        expect(plan.concepts.length).toBeLessThanOrEqual(5);
        expect(new Set(plan.concepts).size).toBe(plan.concepts.length);
        for (const query of plan.queries) {
          expect(query).toBe(query.trim());
          expect(query.length).toBeGreaterThan(0);
          expect(query.length).toBeLessThanOrEqual(64);
          expect(query).not.toMatch(/\s{2,}|答案|选什么|解析/);
        }
      }),
      { numRuns: 200 },
    );
  });

  it('任意文本:规划结果确定,重复输入不会漂移', () => {
    fc.assert(
      fc.property(fc.string({ maxLength: 160 }), (text) => {
        expect(planSearch(text)).toEqual(planSearch(text));
      }),
      { numRuns: 100 },
    );
  });
});
