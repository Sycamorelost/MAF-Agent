import { describe, expect, it } from 'vitest';
import { firstLineTitle, sourceLine } from './messageSink';

describe('messageSink · P0-4 标题/来源纯函数', () => {
  it('首行非空文字作为标题,空行跳过', () => {
    const t = firstLineTitle('\n\n   \n跑通营收拆解\n第二行不参与');
    expect(t).toBe('跑通营收拆解');
  });

  it('超过 40 字符截断', () => {
    const long = '这是一段很长很长的标题内容用来验证截断长度限制是否正确生效不应该被完整保留下来';
    const t = firstLineTitle(long);
    expect(t.length).toBeLessThanOrEqual(40);
    expect(t.startsWith('这是一段')).toBe(true);
  });

  it('全空正文回退默认文案', () => {
    expect(firstLineTitle('   \n\n')).toBe('来自消息的内容');
    expect(firstLineTitle('', '自定义回退')).toBe('自定义回退');
  });

  it('来源行包含会话、时间、角色', () => {
    const line = sourceLine({
      sessionTitle: '实验会话',
      createdAt: '2026-12-14T09:00:00+08:00',
      role: 'assistant',
    });
    expect(line).toContain('实验会话');
    expect(line).toContain('AI');
    expect(line).toContain('2026-12-14T09:00:00+08:00');
  });

  it('消息时间缺失时显示"未知时间",user 显示"我"', () => {
    const line = sourceLine({ sessionTitle: 'x', role: 'user' });
    expect(line).toContain('未知时间');
    expect(line).toContain('我');
  });
});
