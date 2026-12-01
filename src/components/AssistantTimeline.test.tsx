import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { buildAssistantTimeline } from '../lib/assistantTimeline';
import type { SubagentTask } from '../stores/subagents';
import { AssistantTimeline } from './AssistantTimeline';

function block(tool: string, content = 'ok'): string {
  return `\`\`\`maf-tool\n${JSON.stringify({ s: 'builtin', t: tool, ok: true, c: content })}\n\`\`\`\n\n`;
}

function task(id: string, firstSeen: number, patch: Partial<SubagentTask> = {}): SubagentTask {
  return {
    task_id: id,
    parent_id: null,
    role: 'explorer',
    title: `任务 ${id}`,
    status: 'running',
    depth: 1,
    current_action: '读取源码',
    elapsed_ms: 1000,
    receipt: null,
    firstSeen,
    history: ['读取源码'],
    ...patch,
  };
}

describe('assistant 时间线', () => {
  it('子代理不计入普通工具组,并打断两侧分组', () => {
    const content =
      '开始\n\n' +
      block('fs_read_text') +
      block('delegate', '{"task_id":"a1"}') +
      block('fs_read_text') +
      block('fs_list') +
      '结束';
    const segments = buildAssistantTimeline(content);
    expect(segments.map((segment) => segment.kind)).toEqual(['text', 'traces', 'subagent', 'traces', 'text']);
    const groups = segments.filter((segment) => segment.kind === 'traces');
    expect(groups.map((group) => (group.kind === 'traces' ? group.raws.length : 0))).toEqual([1, 2]);
    for (const group of groups) {
      if (group.kind === 'traces') expect(group.raws.join()).not.toContain('delegate');
    }
  });

  it('实时任务按结果 task_id 归位且不重复', () => {
    const live = task('a1', 1, { status: 'completed' });
    const segments = buildAssistantTimeline(
      '前文' + block('delegate', '{"id":"a1","task_id":"a1"}') + block('fs_read_text'),
      [live],
    );
    expect(segments.map((segment) => segment.kind)).toEqual(['text', 'subagent', 'traces']);
    expect(segments[1]).toMatchObject({ kind: 'subagent', task: { task_id: 'a1' } });
    expect(segments.filter((segment) => segment.kind === 'subagent')).toHaveLength(1);
  });

  it('结果未到前暂列末尾,结果到达后移动到真实位置', () => {
    const prefix = '准备\n\n' + block('fs_read_text');
    const running = buildAssistantTimeline(prefix, [task('a1', 1)]);
    expect(running.map((segment) => segment.kind)).toEqual(['text', 'traces', 'subagent']);
    expect(running[2]).toMatchObject({ kind: 'subagent', trace: null });

    const completed = buildAssistantTimeline(prefix + block('delegate', '{"task_id":"a1"}') + '完成', [
      task('a1', 1, { status: 'completed' }),
    ]);
    expect(completed.map((segment) => segment.kind)).toEqual(['text', 'traces', 'subagent', 'text']);
    expect(completed.filter((segment) => segment.kind === 'subagent')).toHaveLength(1);
    expect(completed[2]).toMatchObject({ kind: 'subagent', trace: { tool: 'delegate' } });
  });

  it('旧记录无任务 ID 时仅对提供的当前任务按顺序回退', () => {
    const content = block('delegate', '旧版子任务结果');
    const current = buildAssistantTimeline(content, [task('a1', 1)]);
    expect(current[0]).toMatchObject({ kind: 'subagent', task: { task_id: 'a1' } });

    const history = buildAssistantTimeline(content);
    expect(history).toHaveLength(1);
    expect(history[0]).toMatchObject({ kind: 'subagent', task: null, trace: { tool: 'delegate' } });
  });

  it('历史 AgentTask JSON 还原动作与结构化回执', () => {
    const snapshot = {
      id: 'a1',
      task_id: 'a1',
      parent_id: null,
      role: 'explorer',
      title: '统计目录',
      status: 'completed',
      depth: 1,
      elapsed_ms: 1288,
      current_action: '回执已生成',
      receipt: { status: 'completed', summary: '3', files: ['a.ts'], artifacts: [], issues: [], tests: null },
    };
    const segments = buildAssistantTimeline(
      block('delegate', `【子代理「探索」的执行结果】\n${JSON.stringify(snapshot)}`),
    );
    expect(segments).toHaveLength(1);
    expect(segments[0]).toMatchObject({
      kind: 'subagent',
      task: { task_id: 'a1', title: '统计目录', current_action: '回执已生成', history: [] },
    });
    if (segments[0].kind === 'subagent') {
      expect(segments[0].task?.receipt?.summary).toBe('3');
      expect(segments[0].task?.receipt?.files).toEqual(['a.ts']);
    }
  });

  it('批量委派在同一位置展开为多个平级子代理', () => {
    const result = '{"tasks":[{"task_id":"a1"},{"task_id":"a2"}]}';
    const segments = buildAssistantTimeline(block('spawn_agents', result), [task('a1', 1), task('a2', 2)]);
    expect(segments.map((segment) => segment.kind)).toEqual(['subagent', 'subagent']);
    expect(segments.map((segment) => (segment.kind === 'subagent' ? segment.task?.task_id : ''))).toEqual([
      'a1',
      'a2',
    ]);
  });

  it('共享渲染器把子代理放在两个普通工具之间而非工具组内', () => {
    const content = block('fs_read_text') + block('delegate', '结果') + block('shell_exec');
    const html = renderToStaticMarkup(createElement(AssistantTimeline, { content }));
    expect(html).not.toContain('tool-group');
    expect(html.match(/subagent-card/g)).toHaveLength(1);
    expect(html.indexOf('fs_read_text')).toBeLessThan(html.indexOf('子代理'));
    expect(html.indexOf('子代理')).toBeLessThan(html.indexOf('shell_exec'));
  });
});
