import { describe, expect, it } from 'vitest';
import type { SessionRow } from '../../lib/ipc';
import type { ProjectRow } from '../../lib/ipc/projects';
import {
  filterProjects,
  filterSessions,
  matchesQuery,
  normalizeQuery,
  pruneSelection,
  selectAllVisible,
  toggleSelection,
} from './archiveModel';

function session(id: string, title: string, updated: string, projectId: string | null = null): SessionRow {
  return {
    id,
    title,
    created: updated,
    updated,
    model_id: null,
    memory_version: 1,
    system_prompt: null,
    max_context_messages: 0,
    web_search_enabled: false,
    memory_injection_strategy: 'full',
    agent_id: null,
    active_branch: 'main',
    workbench_mode: 'chat',
    permission_mode: 'ask',
    project_id: projectId,
    archived: true,
    mode: '',
    plan_mode: false,
    pinned: false,
    tags: '',
  };
}

function project(id: string, name: string, path: string, updated: string): ProjectRow {
  return {
    id,
    name,
    path,
    model_override: null,
    shared_context: null,
    sort: 0,
    created: updated,
    updated,
    archived: true,
  };
}

const names = { p1: '写作项目', p2: 'Agent 工程' };

describe('归档搜索', () => {
  it('空查询与纯空白视为不过滤', () => {
    expect(normalizeQuery('   ')).toBe('');
    expect(matchesQuery(['任意标题'], '   ')).toBe(true);
    expect(matchesQuery([null, undefined, ''], '')).toBe(true);
  });

  it('中文标题、项目名与英文路径都能匹配', () => {
    expect(matchesQuery(['周报草稿'], '周报')).toBe(true);
    expect(matchesQuery(['写作项目'], '写作')).toBe(true);
    expect(matchesQuery(['D:\\MyProject\\myAgent'], 'myagent')).toBe(true);
    expect(matchesQuery(['周报草稿'], '月报')).toBe(false);
  });

  it('多个关键词必须同时命中', () => {
    expect(matchesQuery(['周报草稿', '写作项目'], '周报 写作')).toBe(true);
    expect(matchesQuery(['周报草稿', '写作项目'], '周报 月报')).toBe(false);
  });

  it('会话按更新时间倒序，且能用项目名检索', () => {
    const items = [
      session('a', '旧会话', '2026-01-01T00:00:00Z', 'p1'),
      session('b', '新会话', '2026-03-01T00:00:00Z'),
      session('c', '项目会话', '2026-02-01T00:00:00Z', 'p2'),
    ];
    expect(filterSessions(items, '').map((s) => s.id)).toEqual(['b', 'c', 'a']);
    expect(filterSessions(items, '写作', names).map((s) => s.id)).toEqual(['a']);
    expect(filterSessions(items, 'agent 工程', names).map((s) => s.id)).toEqual(['c']);
    expect(filterSessions(items, '不存在的关键词')).toEqual([]);
  });

  it('无法解析的时间排在末尾而不是抛错', () => {
    const items = [session('bad', '坏时间', 'not-a-date'), session('ok', '正常', '2026-01-01T00:00:00Z')];
    expect(filterSessions(items, '').map((s) => s.id)).toEqual(['ok', 'bad']);
  });

  it('项目按名称与路径检索', () => {
    const items = [
      project('p1', '写作项目', 'D:\\docs', '2026-01-01T00:00:00Z'),
      project('p2', 'Agent 工程', 'D:\\MyProject\\myAgent', '2026-02-01T00:00:00Z'),
    ];
    expect(filterProjects(items, '').map((p) => p.id)).toEqual(['p2', 'p1']);
    expect(filterProjects(items, 'docs').map((p) => p.id)).toEqual(['p1']);
    expect(filterProjects(items, '工程').map((p) => p.id)).toEqual(['p2']);
  });
});

describe('批量选择', () => {
  it('切换单项与全选当前筛选结果', () => {
    let selected = toggleSelection(new Set<string>(), 'a');
    expect([...selected]).toEqual(['a']);
    selected = toggleSelection(selected, 'a');
    expect(selected.size).toBe(0);
    expect([...selectAllVisible(['a', 'b'])]).toEqual(['a', 'b']);
    expect(selectAllVisible([]).size).toBe(0);
  });

  it('搜索收窄后剔除不可见项，避免误恢复', () => {
    const selected = new Set(['a', 'b', 'c']);
    expect([...pruneSelection(selected, ['b', 'c'])]).toEqual(['b', 'c']);
    expect(pruneSelection(selected, []).size).toBe(0);
  });
});
