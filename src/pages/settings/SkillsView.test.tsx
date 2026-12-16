import { describe, it, expect } from 'vitest';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { SkillsList } from './SkillsView';

const skills = [
  {
    name: 'expression-polish',
    description: '项目覆盖版',
    triggers: ['润色'],
    source: 'project',
    path: 'D:/demo/.myagent/skills/expression-polish/SKILL.md',
    overrides: ['global', 'builtin'],
  },
  {
    name: 'math-modeling-start',
    description: '内置建模入口',
    triggers: [],
    source: 'builtin',
    path: null,
    overrides: [],
  },
];

describe('SkillsList', () => {
  it('显示生效来源与覆盖关系', () => {
    const html = renderToStaticMarkup(createElement(SkillsList, { skills }));
    expect(html).toContain('expression-polish');
    expect(html).toContain('项目');
    expect(html).toContain('覆盖:全局、内置');
    expect(html).toContain('D:/demo/.myagent/skills/expression-polish/SKILL.md');
  });

  it('内置项不显示磁盘路径，空列表给出提示', () => {
    const html = renderToStaticMarkup(createElement(SkillsList, { skills: [skills[1]] }));
    expect(html).toContain('内置');
    expect(html).not.toContain('SKILL.md');
    const empty = renderToStaticMarkup(createElement(SkillsList, { skills: [] }));
    expect(empty).toContain('当前工作区没有可用 Skills');
  });
});
