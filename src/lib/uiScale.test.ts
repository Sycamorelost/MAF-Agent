// @vitest-environment jsdom
//! 缩放基础设施的冻结测试:
//! - 越界值被 clamp(0.85–1.3)
//! - 写入 CSS 变量与 localStorage
//! - 派发 UI_SCALE_EVENT(xterm 等非 CSS 渲染层靠它跟随)

import { afterEach, describe, expect, it } from 'vitest';
import {
  applyUiScale,
  loadUiScale,
  readUiScale,
  UI_SCALE_EVENT,
  UI_SCALE_MAX,
  UI_SCALE_MIN,
} from './uiScale';

afterEach(() => {
  localStorage.clear();
  document.documentElement.style.removeProperty('--ui-scale');
});

describe('applyUiScale', () => {
  it('写入 CSS 变量与 localStorage', () => {
    expect(applyUiScale(1.15)).toBe(1.15);
    expect(document.documentElement.style.getPropertyValue('--ui-scale')).toBe('1.15');
    expect(localStorage.getItem('maf.uiScale')).toBe('1.15');
  });

  it('越界值被夹到区间内', () => {
    expect(applyUiScale(9)).toBe(UI_SCALE_MAX);
    expect(applyUiScale(0.1)).toBe(UI_SCALE_MIN);
  });

  it('派发缩放事件,detail 为实际生效值', () => {
    const seen: number[] = [];
    const onScale = (e: Event) => seen.push((e as CustomEvent<number>).detail);
    window.addEventListener(UI_SCALE_EVENT, onScale);
    applyUiScale(1.4);
    window.removeEventListener(UI_SCALE_EVENT, onScale);
    expect(seen).toEqual([UI_SCALE_MAX]);
  });
});

describe('readUiScale / loadUiScale', () => {
  it('readUiScale 以 CSS 变量为准', () => {
    document.documentElement.style.setProperty('--ui-scale', '1.2');
    expect(readUiScale()).toBe(1.2);
  });

  it('无变量时回落已保存值', () => {
    localStorage.setItem('maf.uiScale', '0.9');
    expect(readUiScale()).toBe(0.9);
  });

  it('非法值回落 1', () => {
    localStorage.setItem('maf.uiScale', 'abc');
    expect(loadUiScale()).toBe(1);
  });
});
