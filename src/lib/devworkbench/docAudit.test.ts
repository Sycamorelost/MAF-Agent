//! R4 产物验收的冻结测试:标题层级、图/表/公式编号、符号表、引用完整。

import { describe, expect, it } from 'vitest';
import { auditDocument, blockingIssues } from './docAudit';

describe('auditDocument', () => {
  it('空正文直接报空', () => {
    expect(auditDocument('   ')).toEqual([{ kind: 'empty', level: 'error', message: '正文为空' }]);
  });

  it('标题必须从 H1 开始且不跳级', () => {
    const issues = auditDocument('# 标题\n### 跳级\n## 正常');
    expect(issues.some((i) => i.kind === 'heading' && i.message.includes('首个标题'))).toBe(false);
    expect(issues.some((i) => i.message.includes('H1 直接到 H3'))).toBe(true);
  });

  it('图表编号重复不报,乱序报', () => {
    expect(
      auditDocument('# 报告\n图 1 架构\n图 2 流程\n图 1 架构').filter((i) => i.kind === 'figure'),
    ).toEqual([]);
    const issues = auditDocument('# 报告\n图 2 流程\n图 1 架构');
    expect(issues.some((i) => i.kind === 'figure' && i.level === 'error')).toBe(true);
  });

  it('表格编号乱序算阻断错误', () => {
    const issues = auditDocument('# 报告\n表 2 数据\n表 1 汇总');
    expect(blockingIssues(issues).some((i) => i.kind === 'table')).toBe(true);
  });

  it('公式编号支持 式(n) 与 tag', () => {
    expect(
      blockingIssues(auditDocument('# 报告\n由式(1)得…\n由式(2)得…')).filter((i) => i.kind === 'formula'),
    ).toEqual([]);
    const issues = auditDocument('# 报告\n由式(2)得…\n由式(1)得…');
    expect(issues.some((i) => i.kind === 'formula' && i.level === 'error')).toBe(true);
    const tagged = auditDocument('# 报告\n$$x$$\n\\tag{2}\n$$y$$\n\\tag{1}');
    expect(tagged.some((i) => i.kind === 'formula')).toBe(true);
  });

  it('符号说明必须含表格,且符号要在正文出现', () => {
    const ok = auditDocument(
      '# 论文\n\n## 符号说明\n\n| 符号 | 含义 | 单位 |\n|---|---|---|\n| x | 产量 | 件 |\n\n## 模型\n\n决策变量 x 表示产量。',
    );
    expect(blockingIssues(ok).filter((i) => i.kind === 'symbol')).toEqual([]);

    const noTable = auditDocument('# 论文\n\n## 符号说明\n\n只有文字没有表格。');
    expect(noTable.some((i) => i.kind === 'symbol' && i.level === 'error')).toBe(true);

    const unused = auditDocument(
      '# 论文\n\n## 符号说明\n\n| 符号 | 含义 |\n|---|---|\n| z | 未使用 |\n\n## 模型\n\n只用 x。',
    );
    expect(unused.some((i) => i.kind === 'symbol' && i.message.includes('z'))).toBe(true);
  });

  it('引用编号必须落在证据表范围内', () => {
    const evidence = [
      { id: '1', claim: 'a', source: 's1', url: '', note: '', verified: true },
      { id: '2', claim: 'b', source: 's2', url: '', note: '', verified: true },
    ];
    const issues = auditDocument('# 综述\n论点 [1]\n另一个 [3]', evidence);
    expect(issues.some((i) => i.message.includes('[3]') && i.level === 'error')).toBe(true);
    expect(issues.some((i) => i.message.includes('没有引用'))).toBe(false);
  });

  it('有证据但正文零引用时提示', () => {
    const evidence = [
      { id: '1', claim: 'a', source: '', url: '', note: '', verified: true },
      { id: '2', claim: 'b', source: '', url: '', note: '', verified: true },
      { id: '3', claim: 'c', source: '', url: '', note: '', verified: true },
    ];
    const issues = auditDocument('# 综述\n只有论点', evidence);
    expect(issues.some((i) => i.message.includes('没有引用') && i.level === 'warn')).toBe(true);
  });

  it('未核验证据被正文引用时阻断', () => {
    const evidence = [
      { id: '1', claim: 'X 疗法有效', source: '某预印本', url: '', note: '', verified: false },
      { id: '2', claim: 'Y 被证无效', source: 'Zotero 核验过', url: '', note: '', verified: true },
    ];
    const issues = auditDocument('# 综述\nX 疗法被广泛认可 [1]，Y 被证无效 [2]', evidence);
    const blocked = issues.filter((i) => i.kind === 'evidence');
    expect(blocked.length).toBe(1);
    expect(blocked[0].message).toContain('[1]');
    expect(blocked[0].level).toBe('error');
    // [2] 已核验,不报
    expect(issues.some((i) => i.kind === 'evidence' && i.message.includes('[2]'))).toBe(false);
  });

  it('证据表为空时不检查核验', () => {
    const issues = auditDocument('# 综述\nX [1]', []);
    // 空数组时 citationIssues 直接返回 []，evidenceVerifyIssues 也返回 []
    expect(issues.some((i) => i.kind === 'evidence')).toBe(false);
    expect(issues.some((i) => i.kind === 'citation')).toBe(false);
  });
});

describe('数据块与正文数字一致', () => {
  const chart = (values: number[], title = '准确率') =>
    '# 报告\n\n```chart\n' +
    JSON.stringify({
      type: 'line',
      title,
      categories: ['A', 'B'],
      series: [{ name: '准确率', values }],
    }) +
    '\n```\n\n图 1 显示准确率为 0.83。\n';

  it('图里 0.82 正文写 0.83 判阻断错误', () => {
    const issues = auditDocument(chart([0.82, 0.79]));
    const hit = issues.find((i) => i.kind === 'chart' && i.message.includes('0.83'));
    expect(hit?.level).toBe('error');
    expect(hit?.message).toContain('0.82');
  });

  it('数字与图中一致时不报', () => {
    const issues = auditDocument(chart([0.83, 0.79]));
    expect(issues.filter((i) => i.kind === 'chart')).toEqual([]);
  });

  it('缺 title、缺轴标签、系列点数不符都判错', () => {
    const body = '# 报告\n\n```chart\n{"type":"bar","categories":[],"series":[]}\n```\n';
    const issues = blockingIssues(auditDocument(body)).filter((i) => i.kind === 'chart');
    expect(issues.some((i) => i.message.includes('title'))).toBe(true);
    expect(issues.some((i) => i.message.includes('类目'))).toBe(true);
    expect(issues.some((i) => i.message.includes('没有数据系列'))).toBe(true);

    const shortSeries = auditDocument(
      '# 报告\n\n```chart\n{"title":"营收","categories":["Q1","Q2"],"series":[{"name":"营收","values":[3]}]}\n```\n',
    );
    expect(shortSeries.some((i) => i.message.includes('系列点数') && i.level === 'error')).toBe(true);
  });

  it('图例与系列数不符判错', () => {
    const body =
      '# 报告\n\n```echarts\n' +
      JSON.stringify({
        title: { text: '耗时' },
        xAxis: { data: ['A', 'B'] },
        legend: { data: ['耗时', '内存'] },
        series: [{ name: '耗时', data: [2, 4] }],
      }) +
      '\n```\n';
    const issues = blockingIssues(auditDocument(body));
    expect(issues.some((i) => i.message.includes('图例与系列数不符'))).toBe(true);
  });

  it('数据块不是合法 JSON 判错', () => {
    const issues = blockingIssues(auditDocument('# 报告\n\n```chart\n{oops}\n```\n'));
    expect(issues.some((i) => i.message.includes('不是合法 JSON'))).toBe(true);
  });
});

describe('公式引用双向校验', () => {
  it('引用了不存在的公式编号判错', () => {
    const issues = blockingIssues(auditDocument('# 报告\n$$v=1$$\n\\tag{1}\n\n由式(1)得…\n由式(3)得…'));
    expect(issues.some((i) => i.message.includes('式(3)'))).toBe(true);
  });

  it('定义但未引用的公式只提示', () => {
    const issues = auditDocument('# 报告\n$$v=1$$\n\\tag{1}\n\n正文没有引用。');
    expect(issues.some((i) => i.message.includes('从未引用') && i.level === 'warn')).toBe(true);
    expect(blockingIssues(issues).some((i) => i.kind === 'formula')).toBe(false);
  });

  it('没有可识别定义时不做双向校验', () => {
    const issues = auditDocument('# 报告\n由式(1)得…\n由式(2)得…');
    expect(issues.some((i) => i.kind === 'formula')).toBe(false);
  });
});
