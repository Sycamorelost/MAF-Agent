// @vitest-environment jsdom
import { act, createRef } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { useChatSelectionToolbar } from './useChatSelectionToolbar';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function Probe({ listRef }: { listRef: React.RefObject<HTMLDivElement | null> }) {
  const { selTool } = useChatSelectionToolbar(listRef);
  return (
    <div ref={listRef}>
      <article data-msg-id="42">message</article>
      <output data-testid="selection">{selTool ? JSON.stringify(selTool) : ''}</output>
    </div>
  );
}

let container: HTMLDivElement;
let root: Root;
let selectionDescriptor: PropertyDescriptor | undefined;

beforeEach(() => {
  selectionDescriptor = Object.getOwnPropertyDescriptor(window, 'getSelection');
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  if (selectionDescriptor) Object.defineProperty(window, 'getSelection', selectionDescriptor);
});

describe('划词工具栏', () => {
  it('保留完整选区与来源消息，Ctrl+C 不会关闭工具栏', async () => {
    const listRef = createRef<HTMLDivElement>();
    await act(() => {
      root.render(<Probe listRef={listRef} />);
      return Promise.resolve();
    });
    const selected = '选中内容'.repeat(160);
    const textNode = container.querySelector('article')!.firstChild!;
    const range = {
      commonAncestorContainer: textNode,
      getBoundingClientRect: () => ({ width: 120, height: 20, left: 30, top: 40 }),
    };
    Object.defineProperty(window, 'getSelection', {
      configurable: true,
      value: () => ({
        toString: () => selected,
        isCollapsed: false,
        getRangeAt: () => range,
      }),
    });

    await act(() => {
      document.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }));
      return Promise.resolve();
    });
    let value = JSON.parse(container.querySelector('output')!.textContent!);
    expect(value.text).toBe(selected);
    expect(value.text).toHaveLength(640);
    expect(value.msgId).toBe(42);

    await act(() => {
      document.dispatchEvent(new KeyboardEvent('keydown', { key: 'c', ctrlKey: true, bubbles: true }));
      return Promise.resolve();
    });
    value = JSON.parse(container.querySelector('output')!.textContent!);
    expect(value.text).toBe(selected);
  });
});
