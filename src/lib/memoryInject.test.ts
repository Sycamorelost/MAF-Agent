import { describe, it, expect } from 'vitest';
import {
  estimateTokens,
  extractSections,
  injectByStrategy,
  enforceBudget,
  MEMORY_BUDGET_TOKENS,
} from './memoryInject';

const BODY = [
  '# 会话摘要',
  '这是摘要内容。',
  '# 关键事实与结论',
  '事实一。',
  '# 待办 / 未决问题',
  '待办一。',
  '# 文档摘要',
  '文档一:讲多智能体协作。',
  '# 其他',
  '无关内容。',
].join('\n');

describe('estimateTokens', () => {
  it('字符数 / 2 上取整', () => {
    expect(estimateTokens('abcd')).toBe(2);
    expect(estimateTokens('abc')).toBe(2);
    expect(estimateTokens('')).toBe(0);
  });
});

describe('extractSections', () => {
  it('按标题提取指定章节(含标题行)', () => {
    const out = extractSections(BODY, ['会话摘要']);
    expect(out).toContain('# 会话摘要');
    expect(out).toContain('这是摘要内容。');
    expect(out).not.toContain('事实一。');
  });

  it('wanted 为前缀匹配:「待办」命中「待办 / 未决问题」', () => {
    const out = extractSections(BODY, ['待办']);
    expect(out).toContain('待办一。');
  });

  it('同时提取多个章节', () => {
    const out = extractSections(BODY, ['会话摘要', '关键事实与结论']);
    expect(out).toContain('这是摘要内容。');
    expect(out).toContain('事实一。');
    expect(out).not.toContain('无关内容。');
  });

  it('无匹配章节时返回空串', () => {
    expect(extractSections(BODY, ['不存在的章节'])).toBe('');
  });

  it('支持二、三级标题', () => {
    const body = '## 会话摘要\n二级内容\n### 待办\n三级内容';
    const out = extractSections(body, ['会话摘要', '待办']);
    expect(out).toContain('二级内容');
    expect(out).toContain('三级内容');
  });
});

describe('injectByStrategy', () => {
  it('none 策略不注入', () => {
    expect(injectByStrategy(BODY, 'none')).toBe('');
  });

  it('正文为空白时不注入', () => {
    expect(injectByStrategy('   \n ', 'full')).toBe('');
  });

  it('full 策略返回全文', () => {
    expect(injectByStrategy(BODY, 'full')).toBe(BODY);
  });

  it('summary 策略仅取「会话摘要」节', () => {
    const out = injectByStrategy(BODY, 'summary');
    expect(out).toContain('这是摘要内容。');
    expect(out).not.toContain('事实一。');
    expect(out).not.toContain('待办一。');
  });

  it('hybrid 策略取摘要 + 关键事实 + 待办 + 文档摘要', () => {
    const out = injectByStrategy(BODY, 'hybrid');
    expect(out).toContain('这是摘要内容。');
    expect(out).toContain('事实一。');
    expect(out).toContain('待办一。');
    expect(out).toContain('文档一:讲多智能体协作。');
    expect(out).not.toContain('无关内容。');
  });

  it('hybrid 策略纳入用户偏好与约束', () => {
    const body = `${BODY}\n# 用户偏好与约束\n输出使用中文。`;
    const out = injectByStrategy(body, 'hybrid');
    expect(out).toContain('输出使用中文。');
    expect(out).not.toContain('无关内容。');
  });

  it('summary 策略不注入文档摘要', () => {
    const out = injectByStrategy(BODY, 'summary');
    expect(out).not.toContain('文档一:讲多智能体协作。');
  });

  it('摘要类策略提取不到任何章节时回退全文', () => {
    const noHeadings = '没有任何标题的正文';
    expect(injectByStrategy(noHeadings, 'summary')).toBe(noHeadings);
    expect(injectByStrategy(noHeadings, 'hybrid')).toBe(noHeadings);
  });
});

describe('enforceBudget', () => {
  it('预算内原样返回', () => {
    const text = 'a'.repeat(100);
    expect(enforceBudget(text)).toBe(text);
  });

  it('恰好在预算边界(2000 tokens = 4000 字符)不截断', () => {
    const text = 'a'.repeat(MEMORY_BUDGET_TOKENS * 2);
    expect(enforceBudget(text)).toBe(text);
  });

  it('超预算硬截断后含标记,且总长不超过预算', () => {
    const limit = MEMORY_BUDGET_TOKENS * 2;
    const text = 'a'.repeat(limit + 10);
    const out = enforceBudget(text);
    expect(out).toContain('…(记忆过长,已截断)');
    expect(out.length).toBeLessThanOrEqual(limit);
    expect(out.length).toBeGreaterThan(limit - 30);
  });

  it('超预算优先丢资料并保留摘要、关键事实和待办', () => {
    const body = [
      '# 会话摘要',
      '摘'.repeat(900),
      '# 关键事实与结论',
      '实'.repeat(900),
      '# 资料',
      '资'.repeat(1_500),
      '# 待办 / 未决问题',
      '办'.repeat(900),
    ].join('\n');
    const out = enforceBudget(body);
    expect(out).toContain('摘'.repeat(20));
    expect(out).toContain('实'.repeat(20));
    expect(out).toContain('办'.repeat(20));
    expect(out).not.toContain('# 资料');
    expect(out.length).toBeLessThanOrEqual(MEMORY_BUDGET_TOKENS * 2);
  });

  it('自定义节先于资料丢弃,文档摘要先于偏好与待办丢弃', () => {
    const customFirst = [
      '# 会话摘要',
      '摘'.repeat(500),
      '# 关键事实与结论',
      '实'.repeat(500),
      '# 自定义资料',
      '定'.repeat(1_200),
      '# 资料',
      '资'.repeat(1_200),
      '# 待办',
      '办'.repeat(800),
    ].join('\n');
    const out = enforceBudget(customFirst);
    expect(out).not.toContain('# 自定义资料');
    expect(out).toContain('# 资料');

    const docsFirst = [
      '# 会话摘要',
      '摘'.repeat(300),
      '# 关键事实与结论',
      '实'.repeat(300),
      '# 文档摘要',
      '文'.repeat(1_200),
      '# 用户偏好与约束',
      '偏'.repeat(1_200),
      '# 待办',
      '办'.repeat(1_200),
    ].join('\n');
    const docsOut = enforceBudget(docsFirst);
    expect(docsOut).not.toContain('# 文档摘要');
    expect(docsOut).toContain('# 用户偏好与约束');
    expect(docsOut).toContain('# 待办');
  });

  it('不会把代理对切成孤立字符', () => {
    const limit = MEMORY_BUDGET_TOKENS * 2;
    const out = enforceBudget('😀'.repeat(limit));
    const body = out.replace('\n\n…(记忆过长,已截断)', '');
    expect(out.length).toBeLessThanOrEqual(limit);
    const last = body.charCodeAt(body.length - 1);
    expect(last >= 0xd800 && last <= 0xdbff).toBe(false);
  });
});
