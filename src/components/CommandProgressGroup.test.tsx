import { renderToStaticMarkup } from 'react-dom/server';
import { beforeEach, describe, expect, it } from 'vitest';
import { useToolActivityStore, type CommandStatus, type ToolActivity } from '../stores/toolActivity';
import CommandProgressGroup from './CommandProgressGroup';

function activity(
  toolCallId: string,
  status: CommandStatus,
  tool = 'shell_exec',
): ToolActivity {
  return {
    toolCallId,
    tool,
    server: 'local',
    args: '{"command":"pnpm test"}',
    startedAt: Number(toolCallId.replace(/\D/g, '')) || 1,
    elapsedMs: 1000,
    lastLine: `output-${toolCallId}`,
    status,
    logs: ['line-1', 'line-2'],
    logBytes: 100,
    endedAt: status === 'running' || status === 'preparing' ? null : 2000,
  };
}

describe('CommandProgressGroup', () => {
  beforeEach(() => useToolActivityStore.getState().clear('s1'));

  it('自始至终只有一个状态岛,只显示最新一条执行中的命令', () => {
    const entries = [
      ['1', activity('1', 'success', 'fs_read')],
      ['2', activity('2', 'running', 'fs_list')],
      ['3', activity('3', 'running', 'shell_exec')],
    ];
    useToolActivityStore.setState({
      activities: { s1: Object.fromEntries(entries) },
    });
    const html = renderToStaticMarkup(<CommandProgressGroup sessionId="s1" />);
    expect(html).toContain('aria-label="命令执行进度"');
    // 只有最新一条（3）可见,较早的命令与已结束的命令都不出现
    expect(html).toContain('shell_exec');
    expect(html).toContain('output-3');
    expect(html).not.toContain('output-2');
    expect(html).not.toContain('fs_read');
    expect(html).toContain('执行中');
    // 不再出现聚合数量与明细卡片
    expect(html).not.toContain('工具调用 ×');
    expect(html).not.toContain('command-progress-card');
  });

  it('命令执行完自动移除:全部结束或没有活动时不渲染', () => {
    useToolActivityStore.setState({
      activities: {
        s1: {
          '1': activity('1', 'success', 'fs_read'),
          '2': activity('2', 'failed', 'shell_exec'),
        },
      },
    });
    expect(renderToStaticMarkup(<CommandProgressGroup sessionId="s1" />)).toBe('');
    expect(renderToStaticMarkup(<CommandProgressGroup sessionId="empty" />)).toBe('');
  });

  it('准备阶段也占用同一个状态岛', () => {
    useToolActivityStore.setState({
      activities: { s1: { '1': activity('1', 'preparing', 'fs_write') } },
    });
    const html = renderToStaticMarkup(<CommandProgressGroup sessionId="s1" />);
    expect(html).toContain('fs_write');
    expect(html).toContain('准备中');
  });
});
