import { describe, expect, it, vi } from 'vitest';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

import { ChatStatsDetail } from './ChatStats';
import type { SessionUsageStats } from '../../lib/ipc';

// 仅验证渲染分支(node 环境用 renderToStaticMarkup,不需要 DOM)

const stats = (over: Partial<SessionUsageStats> = {}): SessionUsageStats => ({
  requests: 2,
  input_tokens: 100,
  output_tokens: 0,
  cached_tokens: 0,
  uncached_tokens: 0,
  total_tokens: 100,
  cache_unknown_requests: 0,
  hit_requests: 0,
  reported_requests: 0,
  ...over,
});

const detail = (usage: SessionUsageStats | null, fallbackTokens = 0) =>
  renderToStaticMarkup(
    createElement(ChatStatsDetail, {
      usage,
      fallbackTokens,
      model: 'deepseek-chat',
      toolCount: 3,
    }),
  );

describe('会话状态详情 · 缓存三态', () => {
  it('厂商未上报缓存时显示「未知」而不是 0', () => {
    const html = detail(stats({ cache_unknown_requests: 2, reported_requests: 0 }));
    expect(html).toContain('未知');
    expect(html).toContain('2 次');
    expect(html).not.toContain('>0<');
  });

  it('已上报缓存时显示命中 / 未命中数值', () => {
    const html = detail(
      stats({
        requests: 3,
        cached_tokens: 40,
        uncached_tokens: 60,
        reported_requests: 2,
        hit_requests: 2,
      }),
    );
    expect(html).toContain('>40<');
    expect(html).toContain('>60<');
    expect(html).not.toContain('未知');
  });

  it('部分未知时并列显示数值与未知次数', () => {
    const html = detail(
      stats({
        cached_tokens: 40,
        uncached_tokens: 60,
        reported_requests: 1,
        hit_requests: 1,
        cache_unknown_requests: 3,
      }),
    );
    expect(html).toContain('>40<');
    expect(html).toContain('>60<');
    expect(html).toContain('3 次');
  });

  it('无用量记录时用占位符,不显示 0', () => {
    // 合计取自消息流兜底值,与缓存三态无关;命中/未命中必须是占位符
    const html = detail(null, 999);
    expect(html).toContain('—');
    expect(html).toContain('>999<');
    expect(html).not.toContain('>0<');
  });
});
