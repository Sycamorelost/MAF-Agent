import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import MessageBubble, { type BubbleMessage } from './MessageBubble';

function message(content: string): BubbleMessage {
  return {
    id: 1,
    role: 'user',
    content,
    model_id: null,
    created: '',
    attachments: null,
    sources: null,
    reasoning: '',
    tokens: 0,
    partial: false,
  };
}

describe('MessageBubble 长消息', () => {
  it('超过旧预览阈值仍完整显示且没有展开全文入口', () => {
    const content = `${'长'.repeat(8500)}END_MARKER`;
    const html = renderToStaticMarkup(<MessageBubble msg={message(content)} />);
    expect(html).toContain('END_MARKER');
    expect(html).not.toContain('展开全文');
    expect(html).not.toContain('msg-expand');
  });

  it('空消息保持空态，不渲染折叠控件', () => {
    const html = renderToStaticMarkup(<MessageBubble msg={message('')} />);
    expect(html).not.toContain('展开全文');
    expect(html).not.toContain('收起');
  });
});
