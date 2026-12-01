import { beforeEach, describe, expect, it } from 'vitest';
import { useToolActivityStore } from './toolActivity';

const reset = () => useToolActivityStore.setState({ bySession: {} });

const start = (sessionId = 's1', toolCallId = 'c1') =>
  useToolActivityStore.getState().start(sessionId, {
    toolCallId,
    tool: 'shell_exec',
    server: 'local',
    args: '{"command":"npm test"}',
  });

const current = (sessionId = 's1') => useToolActivityStore.getState().bySession[sessionId];

describe('toolActivity store · P0-A 工具执行活动', () => {
  beforeEach(() => reset());

  it('start 写入活动,startedAt 为当前时间且 elapsedMs/lastLine 为空', () => {
    const before = Date.now();
    start();
    const a = current();
    expect(a).toBeDefined();
    expect(a!.toolCallId).toBe('c1');
    expect(a!.tool).toBe('shell_exec');
    expect(a!.server).toBe('local');
    expect(a!.args).toBe('{"command":"npm test"}');
    expect(a!.elapsedMs).toBeNull();
    expect(a!.lastLine).toBeNull();
    expect(a!.startedAt).toBeGreaterThanOrEqual(before);
    expect(a!.startedAt).toBeLessThanOrEqual(Date.now());
  });

  it('progress 取最后一个非空行,折叠空白并截断 300 字符', () => {
    start();
    const long = 'x'.repeat(400);
    useToolActivityStore.getState().progress('s1', 'c1', `line1\n\n  foo   bar  \n${long}\n`);
    expect(current()!.lastLine).toBe('x'.repeat(300));

    useToolActivityStore.getState().progress('s1', 'c1', '  a   b  ');
    expect(current()!.lastLine).toBe('a b');
  });

  it('progress 的 toolCallId 不匹配时忽略', () => {
    start();
    useToolActivityStore.getState().progress('s1', 'c1', 'first');
    useToolActivityStore.getState().progress('s1', 'other', 'second');
    expect(current()!.lastLine).toBe('first');
  });

  it('progress 没有非空行时忽略', () => {
    start();
    useToolActivityStore.getState().progress('s1', 'c1', 'first');
    useToolActivityStore.getState().progress('s1', 'c1', '\n\n   \n');
    expect(current()!.lastLine).toBe('first');
  });

  it('heartbeat 更新 elapsedMs', () => {
    start();
    useToolActivityStore.getState().heartbeat('s1', 12345);
    expect(current()!.elapsedMs).toBe(12345);
  });

  it('clear 后该会话活动为 undefined', () => {
    start();
    useToolActivityStore.getState().clear('s1');
    expect(current()).toBeUndefined();
  });
});
