// @vitest-environment jsdom
//! 主导航底部「设置」:单一入口,点击进入设置页并高亮。
//! 侧栏分组子菜单已删除(与设置页左侧正式分区导航重复),这里守住"不再展开第二套导航"。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { MemoryRouter, Routes, Route, useLocation } from 'react-router-dom';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { NavRail } from './NavRail';

const listen = vi.hoisted(() => vi.fn());

vi.mock('@tauri-apps/api/event', () => ({ listen }));
vi.mock('../../lib/ipc', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../lib/ipc')>();
  return {
    ...actual,
    navOrderList: vi.fn().mockResolvedValue([]),
    navHiddenList: vi.fn().mockResolvedValue([]),
  };
});
vi.mock('../../stores/sessions', () => ({
  useSessionsStore: (
    sel: (s: { sessions: unknown[]; navOrder: unknown[]; navHidden: unknown[] }) => unknown,
  ) => sel({ sessions: [], navOrder: [], navHidden: [] }),
}));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

listen.mockResolvedValue(() => {});

/** 探针:渲染当前路由,便于断言点击后的导航结果 */
function Probe() {
  const loc = useLocation();
  return (
    <div>
      <div data-testid="loc">{loc.pathname + loc.search}</div>
      <NavRail foot />
    </div>
  );
}

let container: HTMLDivElement;
let root: Root;

function render(entry: string) {
  act(() => {
    root.render(
      <MemoryRouter initialEntries={[entry]}>
        <Routes>
          <Route path="/" element={<Probe />} />
          <Route path="/settings" element={<Probe />} />
        </Routes>
      </MemoryRouter>,
    );
  });
}

function settingsBtn(): HTMLButtonElement {
  return container.querySelector<HTMLButtonElement>('.nav-rail.foot .nav-item')!;
}

beforeEach(() => {
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

describe('底部「设置」入口', () => {
  it('只渲染一个设置按钮,不再展开第二套分组子菜单', () => {
    render('/settings?tab=providers');
    expect(container.querySelectorAll('.nav-rail.foot .nav-item')).toHaveLength(1);
    expect(container.querySelector('.nav-sub-wrap')).toBeNull();
    expect(container.querySelector('.nav-submenu')).toBeNull();
  });

  it('点击设置进入设置页', () => {
    render('/');
    act(() => settingsBtn().click());
    expect(container.querySelector('[data-testid="loc"]')?.textContent).toBe('/settings');
  });

  it('设置页内保持高亮与 aria-current', () => {
    render('/settings?tab=agents');
    expect(settingsBtn().classList.contains('active')).toBe(true);
    expect(settingsBtn().getAttribute('aria-current')).toBe('page');
  });

  it('非设置页不高亮', () => {
    render('/');
    expect(settingsBtn().classList.contains('active')).toBe(false);
    expect(settingsBtn().getAttribute('aria-current')).toBeNull();
  });
});
