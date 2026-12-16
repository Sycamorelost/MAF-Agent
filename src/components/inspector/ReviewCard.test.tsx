// @vitest-environment jsdom
//! P7 评审卡:风险按层分组、阻断项显式提示、旧扁平数据不崩。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../../lib/ipc/review', () => ({
  reviewSummary: vi.fn(),
  reviewExport: vi.fn(),
}));

import { reviewSummary, type ReviewData, type ReviewRisk } from '../../lib/ipc/review';
import { ReviewCard } from './ReviewCard';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const risk = (over: Partial<ReviewRisk> = {}): ReviewRisk => ({
  rule_id: 'conflict_marker',
  layer: 'static',
  level: 'high',
  file: 'src/a.ts',
  line: 2,
  reason: '改动文件里仍有未解决的合并冲突标记',
  suggestion: '解决冲突后再验证',
  blocking: true,
  ...over,
});

const base = (over: Partial<ReviewData> = {}): ReviewData => ({
  session_id: 's1',
  checkpoint_id: 'cp1',
  created: null,
  changed: [{ path: 'src/a.ts', size: 10, binary: false }],
  risks: [risk()],
  layers: [],
  blocking: 1,
  evidence: [],
  unverified: [],
  ...over,
});

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.clearAllMocks();
});

const mount = async (data: ReviewData) => {
  vi.mocked(reviewSummary).mockResolvedValue(data);
  await act(async () => {
    root.render(<ReviewCard sessionId="s1" />);
    await Promise.resolve();
  });
};

describe('ReviewCard 分层评审', () => {
  it('按层分组展示,并显式标出阻断项数量', async () => {
    await mount(
      base({
        risks: [
          risk(),
          risk({ rule_id: 'no_test_run', layer: 'evidence', level: 'medium', blocking: false }),
        ],
        layers: [
          { id: 'static', label: '静态扫描', count: 1, risks: [risk()] },
          {
            id: 'evidence',
            label: '验证证据',
            count: 1,
            risks: [risk({ rule_id: 'no_test_run', layer: 'evidence', level: 'medium', blocking: false })],
          },
        ],
      }),
    );
    expect(container.textContent).toContain('静态扫描');
    expect(container.textContent).toContain('验证证据');
    expect(container.textContent).toContain('阻断 1 项');
  });

  it('没有分层数据时退回扁平风险列表', async () => {
    await mount(base({ layers: [] }));
    expect(container.textContent).toContain('改动文件里仍有未解决的合并冲突标记');
    expect(container.textContent).not.toContain('静态扫描');
  });

  it('没有改动时不渲染阻断提示', async () => {
    await mount(base({ changed: [], risks: [], layers: [], blocking: 0, checkpoint_id: null }));
    expect(container.textContent).toContain('无需评审');
    expect(container.textContent).not.toContain('阻断');
  });
});
