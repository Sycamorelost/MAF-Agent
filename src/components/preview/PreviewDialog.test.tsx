// @vitest-environment jsdom
//! PreviewDialog 弹窗外壳回归。
//!
//! 关键约束:必须 Portal 到 body,否则虚拟消息项的 `contain: layout`
//! 会把 position:fixed 的包含块变成消息项,弹层跑到消息中间。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { PreviewDialog } from './PreviewDialog';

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
  document.body.style.overflow = '';
});

function mount(onClose: () => void, title?: string) {
  act(() => {
    root.render(
      <PreviewDialog label="script.py" title={title} onClose={onClose}>
        <div data-testid="pv-content">预览内容</div>
      </PreviewDialog>,
    );
  });
  const backdrop = document.body.querySelector<HTMLElement>('.pv-dialog-backdrop');
  const panel = document.body.querySelector<HTMLElement>('.pv-dialog');
  if (!backdrop || !panel) throw new Error('弹窗没有渲染');
  return { backdrop, panel };
}

describe('PreviewDialog', () => {
  it('Portal 到 body,并带模态语义', () => {
    const { panel } = mount(vi.fn());

    expect(container.querySelector('.pv-dialog')).toBeNull();
    expect(panel).not.toBeNull();
    expect(panel.getAttribute('role')).toBe('dialog');
    expect(panel.getAttribute('aria-modal')).toBe('true');
    expect(panel.getAttribute('aria-label')).toBe('script.py');
    expect(document.body.querySelector('[data-testid="pv-content"]')).not.toBeNull();
  });

  it('传 title 时渲染标题条', () => {
    mount(vi.fn(), 'long.txt');
    expect(document.body.querySelector('.pv-dialog-head')?.textContent).toBe('long.txt');
  });

  it('ESC 关闭', () => {
    const onClose = vi.fn();
    mount(onClose);

    act(() => {
      // 从 body 冒泡,模拟真实按键路径(弹窗内容/body 持有焦点)
      document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    });

    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('点遮罩关闭,点面板内容不关闭', () => {
    const onClose = vi.fn();
    const { backdrop } = mount(onClose);

    act(() => {
      document.body.querySelector('[data-testid="pv-content"]')!
        .dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
    });
    expect(onClose).not.toHaveBeenCalled();

    act(() => {
      backdrop.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
    });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('打开时锁定背景滚动,关闭后恢复并回收焦点', () => {
    const trigger = document.createElement('button');
    document.body.appendChild(trigger);
    trigger.focus();
    expect(document.activeElement).toBe(trigger);

    mount(vi.fn());
    expect(document.body.style.overflow).toBe('hidden');

    // 卸载弹窗(等价于关闭)后恢复滚动与焦点
    act(() => root.render(<div />));
    expect(document.body.style.overflow).toBe('');
    expect(document.activeElement).toBe(trigger);

    trigger.remove();
  });
});
