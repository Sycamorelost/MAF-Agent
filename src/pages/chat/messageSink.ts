/**
 * P0-4 消息沉淀的纯函数:从消息正文提取"用于任务/笔记"的标题与来源引用。
 *
 * 抽成独立模块便于单测,不依赖 React / IPC;useMessageActions 直接调用此处。
 */

/**
 * 从消息正文提取首行非空文字,作为任务 / 笔记标题。
 * - 按行切分,跳过纯空白行;
 * - 截断到 40 字符(中文按字符计),避免标题过长;
 * - 全部为空时回退到默认文案。
 */
export function firstLineTitle(content: string, fallback = '来自消息的内容', max = 40): string {
  const first = content
    .split('\n')
    .map((l) => l.trim())
    .find((l) => l.length > 0);
  if (!first) return fallback;
  return first.length > max ? first.slice(0, max) : first;
}

/**
 * 拼出"来源引用行"——笔记正文头部用来追溯消息出处。
 * 形如:`> 来源:会话「X」 · 消息时间 2026-12-14 · 角色 AI`
 */
export function sourceLine(opts: {
  sessionTitle: string;
  createdAt?: string;
  role?: string;
}): string {
  const when = opts.createdAt?.trim() || '未知时间';
  const who = opts.role === 'user' ? '我' : 'AI';
  return `> 来源:会话「${opts.sessionTitle}」 · 消息时间 ${when} · 角色 ${who}`;
}
