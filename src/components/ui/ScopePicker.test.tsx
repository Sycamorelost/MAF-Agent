// @vitest-environment jsdom
//! `ui/ScopePicker`：受控勾选组。全选/反选、锁定项不可关、未知 key 不透传。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ScopePicker, type ScopeOption } from './ScopePicker';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const OPTIONS: ScopeOption[] = [
  { key: 'db', label: '数据库' },
  { key: 'attachments', label: '附件' },
  { key: 'notes', label: '笔记' },
];

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  host = document.createElement('div');
  document.body.appendChild(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

function render(value: string[], onChange = vi.fn(), props: Partial<Parameters<typeof ScopePicker>[0]> = {}) {
  act(() => {
    root.render(
      <ScopePicker options={OPTIONS} value={value} onChange={onChange} {...props} />,
    );
  });
  return onChange;
}

function checkbox(label: string): HTMLInputElement {
  const row = [...host.querySelectorAll('label')].find((l) => l.textContent?.includes(label));
  const input = row?.querySelector('input');
  if (!input) throw new Error(`找不到勾选项: ${label}`);
  return input;
}

describe('ui/ScopePicker', () => {
  it('按 value 渲染勾选态', () => {
    render(['db', 'notes']);
    expect(checkbox('数据库').checked).toBe(true);
    expect(checkbox('附件').checked).toBe(false);
    expect(checkbox('笔记').checked).toBe(true);
  });

  it('点击未选中项回调含该 key', () => {
    const onChange = render(['db']);
    act(() => checkbox('附件').click());
    expect(onChange).toHaveBeenCalledWith(['db', 'attachments']);
  });

  it('locked 项恒选中且不可取消', () => {
    const onChange = render(['notes'], vi.fn(), { locked: ['db'] });
    const db = checkbox('数据库');
    expect(db.checked).toBe(true);
    expect(db.disabled).toBe(true);
    act(() => db.click());
    expect(onChange).not.toHaveBeenCalled();
  });

  it('未知 key 不透传给回调', () => {
    const onChange = render(['db', 'ghost']);
    act(() => checkbox('笔记').click());
    expect(onChange).toHaveBeenCalledWith(['db', 'notes']);
  });

  it('全选与反选', () => {
    const onChange = render(['db']);
    act(() => [...host.querySelectorAll('button')].find((b) => b.textContent === '全选')!.click());
    expect(onChange).toHaveBeenLastCalledWith(['db', 'attachments', 'notes']);

    act(() => [...host.querySelectorAll('button')].find((b) => b.textContent === '反选')!.click());
    expect(onChange).toHaveBeenLastCalledWith(['attachments', 'notes']);
  });

  it('反选时锁定项仍保留', () => {
    const onChange = render(['db'], vi.fn(), { locked: ['db'] });
    act(() => [...host.querySelectorAll('button')].find((b) => b.textContent === '反选')!.click());
    expect(onChange).toHaveBeenLastCalledWith(['db', 'attachments', 'notes']);
  });

  it('disabled 时点击不回调', () => {
    const onChange = render(['db'], vi.fn(), { disabled: true });
    act(() => checkbox('附件').click());
    expect(onChange).not.toHaveBeenCalled();
  });
});
