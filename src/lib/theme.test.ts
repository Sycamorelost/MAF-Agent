// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { initTheme } from './theme';
import { useThemeStore } from '../stores/theme';

describe('initTheme', () => {
  beforeEach(() => {
    document.documentElement.removeAttribute('data-theme');
    document.documentElement.removeAttribute('data-density');
    localStorage.clear();
  });

  afterEach(() => {
    document.documentElement.removeAttribute('data-theme');
    document.documentElement.removeAttribute('data-density');
    localStorage.clear();
  });

  it('applies data-theme from the store and is idempotent', () => {
    useThemeStore.getState().applyTheme('midnight');
    initTheme();
    expect(document.documentElement.getAttribute('data-theme')).toBe('midnight');
    // 幂等：再调一次属性仍是单个值，不叠加不报错
    initTheme();
    expect(document.documentElement.getAttribute('data-theme')).toBe('midnight');
    expect(document.documentElement.getAttributeNames().filter((n) => n === 'data-theme').length).toBe(1);
  });

  it('applies data-density when present in localStorage', () => {
    localStorage.setItem('metaagent.density', 'compact');
    initTheme();
    expect(document.documentElement.getAttribute('data-density')).toBe('compact');
  });

  it('re-reads localStorage so another window theme change applies', () => {
    // 模拟主窗换肤：本窗 store 仍是旧值，只有 localStorage 变了
    localStorage.setItem('metaagent.theme', 'pine');
    initTheme();
    expect(document.documentElement.getAttribute('data-theme')).toBe('pine');
  });
});
