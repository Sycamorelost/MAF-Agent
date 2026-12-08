import { beforeEach, describe, expect, it } from 'vitest';
import { useToolActivityStore } from './toolActivity';

const reset = () => useToolActivityStore.setState({ bySession: {}, activities: {} });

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

  it('并行命令按 toolCallId 独立保存，乱序进度不会互相覆盖', () => {
    start('s1', 'c1');
    start('s1', 'c2');
    useToolActivityStore.getState().progress('s1', 'c1', 'first command');
    useToolActivityStore.getState().progress('s1', 'c2', 'second command');
    const all = useToolActivityStore.getState().activities.s1!;
    expect(Object.keys(all)).toEqual(['c1', 'c2']);
    expect(all.c1.lastLine).toBe('first command');
    expect(all.c2.lastLine).toBe('second command');
    expect(current()!.toolCallId).toBe('c2');
  });

  it('日志剥离控制序列，限制行数与总量，空 chunk 不产生空日志', () => {
    start();
    useToolActivityStore.getState().progress('s1', 'c1', '\u001b[31mred\u001b[0m\n\n');
    for (let i = 0; i < 230; i += 1) {
      useToolActivityStore.getState().progress('s1', 'c1', `line-${i}-${'x'.repeat(400)}`);
    }
    const a = useToolActivityStore.getState().activities.s1!.c1;
    expect(a.logs.length).toBeGreaterThan(0);
    expect(a.logs.length).toBeLessThanOrEqual(200);
    expect(a.logBytes).toBeLessThanOrEqual(64 * 1024);
    expect(a.logs.some((line) => line.includes('\u001b'))).toBe(false);
    expect(a.logs.every(Boolean)).toBe(true);
  });

  it('命令终态独立更新，其他运行命令仍保持兼容活动指针', () => {
    start('s1', 'c1');
    start('s1', 'c2');
    useToolActivityStore.getState().finish('s1', 'c2', {
      ok: false,
      elapsedMs: 1200,
      content: 'permission denied',
    });
    const all = useToolActivityStore.getState().activities.s1!;
    expect(all.c2.status).toBe('failed');
    expect(all.c2.elapsedMs).toBe(1200);
    expect(all.c1.status).toBe('running');
    expect(current()!.toolCallId).toBe('c1');
  });

  it('取消只影响指定会话，会话之间完全隔离', () => {
    start('s1', 'c1');
    start('s2', 'c2');
    useToolActivityStore.getState().cancel('s1');
    expect(useToolActivityStore.getState().activities.s1!.c1.status).toBe('cancelled');
    expect(useToolActivityStore.getState().activities.s2!.c2.status).toBe('running');
  });
});
