// @vitest-environment jsdom
//! 场景页/交付卡的关键路径渲染测试:预设可见、大纲编号、里程碑逾期、交付清单齐全。

import { act, type ReactNode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../../lib/ipc/session', () => ({ todoAppend: vi.fn() }));
vi.mock('../../lib/ipc', () => ({ listDeliverables: vi.fn().mockResolvedValue([]) }));

import { ScenarioPresets } from './ScenarioPresets';
import { OutlineCard } from './OutlineCard';
import { MilestoneCard } from './MilestoneCard';
import { DeliveryCard } from '../inspector/DeliveryCard';
import { useOutlineStore } from '../../stores/outline';
import { useMilestonesStore } from '../../stores/milestones';
import { useDeliverablesStore } from '../../stores/deliverables';
import { newOutlineNode } from '../../lib/outline';
import { newMilestone } from '../../lib/milestones';
import type { DeliverableDto } from '../../lib/ipc/deliverable';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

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
});

const render = async (node: ReactNode) => {
  await act(() => {
    root.render(node);
    return Promise.resolve();
  });
};

describe('场景页关键路径', () => {
  it('三类预设与建议 Agent 可见', async () => {
    await render(<ScenarioPresets sessionId="s1" />);
    expect(container.textContent).toContain('大作业');
    expect(container.textContent).toContain('汇报');
    expect(container.textContent).toContain('研究');
    expect(container.textContent).toContain('deep-researcher');
  });

  it('大纲按层级显示编号', async () => {
    const a = newOutlineNode('背景', 1);
    const b = newOutlineNode('现状', 2);
    useOutlineStore.setState({ bySession: { s1: [a, b] } });
    await render(<OutlineCard sessionId="s1" lastMessageId={null} artifactPaths={[]} />);
    expect(container.textContent).toContain('1');
    expect(container.textContent).toContain('1.1');
    expect(container.textContent).toContain('现状');
  });

  it('里程碑显示逾期天数', async () => {
    const m = newMilestone('初稿', '2020-01-01');
    useMilestonesStore.setState({ bySession: { s1: [m] } });
    await render(<MilestoneCard sessionId="s1" />);
    expect(container.textContent).toContain('已逾期');
  });

  it('交付清单四项齐全时显示已齐全', async () => {
    const d = (over: Partial<DeliverableDto>): DeliverableDto => ({
      id: 1,
      session_id: 's1',
      message_id: null,
      kind: 'file',
      path: 'a.ts',
      name: 'a.ts',
      mime: null,
      size: 1,
      note: null,
      created: '',
      ...over,
    });
    useDeliverablesStore.setState({
      bySession: {
        s1: [
          d({ id: 1, path: 'src/App.tsx', name: 'App.tsx' }),
          d({ id: 2, path: 'README.md', name: 'README.md', kind: 'doc' }),
          d({ id: 3, path: 'docs/运行.md', name: '运行说明.md', kind: 'doc' }),
          d({ id: 4, path: 'shot.png', name: 'shot.png', kind: 'image' }),
        ],
      },
    });
    await render(<DeliveryCard sessionId="s1" />);
    expect(container.textContent).toContain('已齐全');
    expect(container.textContent).toContain('交付清单');
  });
});
