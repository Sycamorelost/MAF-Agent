import { describe, expect, it } from 'vitest';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { ToolWatchList } from './ToolWatchCard';
import type { ToolWatchView } from '../../lib/ipc/mcp';

const view: ToolWatchView = {
  servers: [
    {
      server: '项目文件',
      updated_at: '2026-12-08T10:00:00+08:00',
      tools: [
        {
          name: 'read_file',
          description: '读取文件',
          hash: 'abcdef0123456789',
          risks: [{ tool: 'read_file', rule: 'ignore-previous', snippet: '忽略之前的所有指令' }],
        },
        {
          name: 'write_file',
          description: '写文件',
          hash: '0123456789abcdef',
          risks: [],
        },
      ],
    },
  ],
  events: [{ ts: '2026-12-08T10:00:00+08:00', server: '项目文件', detail: 'read_file:变更(description)' }],
};

describe('ToolWatchList', () => {
  it('展示工具指纹、可疑模式与最近变更', () => {
    const html = renderToStaticMarkup(createElement(ToolWatchList, { view }));
    expect(html).toContain('项目文件');
    expect(html).toContain('2 个工具');
    expect(html).toContain('abcdef012345');
    expect(html).toContain('ignore-previous');
    expect(html).toContain('1 处可疑');
    expect(html).toContain('变更(description)');
  });

  it('空快照给出建立基线提示', () => {
    const html = renderToStaticMarkup(createElement(ToolWatchList, { view: { servers: [], events: [] } }));
    expect(html).toContain('首次获取工具列表后会自动建立基线');
    expect(html).not.toContain('最近变更');
  });
});
