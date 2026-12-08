// @vitest-environment jsdom
//! ImageRenderer:极端图片(损坏/无法解码)要有可读兜底,不能只剩破图图标。

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { ImageRenderer } from './ImageRenderer';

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

describe('ImageRenderer', () => {
  it('正常图片渲染在统一的 .pv-image 舞台里', () => {
    act(() => {
      root.render(<ImageRenderer content={{ kind: 'dataUrl', dataUrl: 'data:image/png;base64,AA==' }} />);
    });
    expect(container.querySelector('.pv-image img')).not.toBeNull();
  });

  it('解码失败时替换为可读提示', () => {
    act(() => {
      root.render(<ImageRenderer content={{ kind: 'dataUrl', dataUrl: 'data:image/png;base64,bad' }} />);
    });
    const img = container.querySelector('img')!;
    act(() => {
      img.dispatchEvent(new Event('error'));
    });
    expect(container.querySelector('img')).toBeNull();
    expect(container.querySelector('.pv-image-error')?.textContent).toContain('无法解码');
  });

  it('极小图片按整数倍放大并标注原始尺寸', () => {
    act(() => {
      root.render(<ImageRenderer content={{ kind: 'dataUrl', dataUrl: 'data:image/png;base64,AA==' }} />);
    });
    const img = container.querySelector('img')!;
    Object.defineProperty(img, 'naturalWidth', { value: 1, configurable: true });
    Object.defineProperty(img, 'naturalHeight', { value: 1, configurable: true });
    act(() => {
      img.dispatchEvent(new Event('load'));
    });
    const note = container.querySelector('.pv-image-note');
    expect(note?.textContent).toContain('1×1');
    expect(note?.textContent).toContain('64×');
    // 放大尺寸走 CSS 变量,缩略层可用同名规则覆盖
    expect(img.style.getPropertyValue('--pv-tiny-w')).toBe('64px');
    expect(img.style.getPropertyValue('--pv-tiny-h')).toBe('64px');
    expect(container.querySelector('.pv-image')?.classList.contains('is-tiny')).toBe(true);
  });

  it('常规尺寸图片不放大、不出现尺寸说明', () => {
    act(() => {
      root.render(<ImageRenderer content={{ kind: 'dataUrl', dataUrl: 'data:image/png;base64,AA==' }} />);
    });
    const img = container.querySelector('img')!;
    Object.defineProperty(img, 'naturalWidth', { value: 800, configurable: true });
    Object.defineProperty(img, 'naturalHeight', { value: 600, configurable: true });
    act(() => {
      img.dispatchEvent(new Event('load'));
    });
    expect(container.querySelector('.pv-image-note')).toBeNull();
    expect(img.style.width).toBe('');
    expect(container.querySelector('.pv-image')?.classList.contains('is-tiny')).toBe(false);
  });
});
