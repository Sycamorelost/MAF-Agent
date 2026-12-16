// @vitest-environment jsdom
//! 设置页左栏分组折叠:默认仅展开激活项所在组、激活组恒展开、手动折叠态持久化。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { MemoryRouter, Routes, Route } from 'react-router-dom';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import SettingsPage from './SettingsPage';

// 重量子视图与数据 hook 全部打桩,仅隔离左栏分组折叠行为
vi.mock('@tauri-apps/api/app', () => ({ getVersion: () => Promise.resolve('1.0.0') }));
vi.mock('./settings/useProviderAdmin', () => ({ useProviderAdmin: () => ({}) }));
vi.mock('./settings/useGeneralSettings', () => ({ useGeneralSettings: () => ({}) }));
vi.mock('./settings/useUsageData', () => ({ useUsageData: () => ({}) }));
vi.mock('./settings/UsageView', () => ({ UsageView: () => null }));
vi.mock('./settings/ProvidersView', () => ({ ProvidersView: () => null }));
vi.mock('./settings/MemoryView', () => ({ MemoryView: () => null }));
vi.mock('./settings/SearchView', () => ({ SearchView: () => null }));
vi.mock('./settings/MediaView', () => ({ MediaView: () => null }));
vi.mock('./settings/StorageView', () => ({ StorageView: () => null }));
vi.mock('./settings/AboutView', () => ({ AboutView: () => null }));
vi.mock('./settings/NavMenuView', () => ({ NavMenuView: () => null }));
vi.mock('./settings/AppearanceView', () => ({ AppearanceView: () => null }));
vi.mock('./settings/McpView', () => ({ McpView: () => null }));
vi.mock('./settings/AgentsView', () => ({ AgentsView: () => null }));
vi.mock('./settings/SkillsView', () => ({ SkillsView: () => null }));
vi.mock('./settings/AutomationCard', () => ({ AutomationCard: () => null }));
vi.mock('./settings/WritingView', () => ({ WritingView: () => null }));
vi.mock('./settings/NotesView', () => ({ NotesView: () => null }));
vi.mock('./settings/DiagnosticsView', () => ({ DiagnosticsView: () => null }));
vi.mock('./settings/TestCoverageView', () => ({ TestCoverageView: () => null }));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let container: HTMLDivElement;
let root: Root;

const flush = () =>
  Promise.resolve()
    .then(() => Promise.resolve())
    .then(() => Promise.resolve());

async function render(entry = '/settings') {
  await act(async () => {
    root.render(
      <MemoryRouter initialEntries={[entry]}>
        <Routes>
          <Route path="/settings" element={<SettingsPage />} />
        </Routes>
      </MemoryRouter>,
    );
    await flush();
  });
}

function grpBtn(label: string): HTMLButtonElement {
  return [...container.querySelectorAll<HTMLButtonElement>('.set-nav .grp')].find((b) =>
    b.textContent?.includes(label),
  )!;
}
function isCollapsed(label: string): boolean {
  return grpBtn(label).closest('.grp-wrap')!.classList.contains('collapsed');
}

beforeEach(() => {
  localStorage.clear();
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  localStorage.clear();
});

describe('设置页左栏分组折叠', () => {
  it('首次访问默认只展开当前 tab 所在组,其余折叠', async () => {
    await render('/settings?tab=providers');
    expect(isCollapsed('模型与能力')).toBe(false);
    expect(isCollapsed('检索与扩展')).toBe(true);
    expect(isCollapsed('学术与写作')).toBe(true);
    expect(isCollapsed('界面与交互')).toBe(true);
    expect(isCollapsed('系统与数据')).toBe(true);
  });

  it('激活项切换到其它组后,新组自动展开', async () => {
    await render('/settings?tab=writing');
    expect(isCollapsed('学术与写作')).toBe(false);
    expect(isCollapsed('模型与能力')).toBe(true);
  });

  it('点击分组标题可展开已折叠的组', async () => {
    await render('/settings?tab=providers');
    expect(isCollapsed('检索与扩展')).toBe(true);
    act(() => grpBtn('检索与扩展').click());
    expect(isCollapsed('检索与扩展')).toBe(false);
    expect(grpBtn('检索与扩展').getAttribute('aria-expanded')).toBe('true');
  });

  it('激活项所在组恒展开,点击标题也折叠不掉', async () => {
    await render('/settings?tab=providers');
    act(() => grpBtn('模型与能力').click());
    expect(isCollapsed('模型与能力')).toBe(false);
  });

  it('手动展开的组在本次停留内保持展开', async () => {
    await render('/settings?tab=providers');
    act(() => grpBtn('系统与数据').click());
    expect(isCollapsed('系统与数据')).toBe(false);
    act(() => grpBtn('系统与数据').click());
    expect(isCollapsed('系统与数据')).toBe(true);
  });

  it('不落盘:重新进入设置页回到只展开当前组', async () => {
    await render('/settings?tab=providers');
    act(() => grpBtn('检索与扩展').click());
    expect(isCollapsed('检索与扩展')).toBe(false);
    // 卸载后重新挂载
    act(() => root.unmount());
    root = createRoot(container);
    await render('/settings?tab=providers');
    expect(isCollapsed('检索与扩展')).toBe(true);
    expect(isCollapsed('模型与能力')).toBe(false);
  });
});
