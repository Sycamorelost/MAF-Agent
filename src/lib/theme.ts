import { readTheme, useThemeStore } from '../stores/theme';

const LS_DENSITY = 'metaagent.density';

/**
 * 多窗口主题初始化：**重读 localStorage** 后套 `data-theme`（+ 可选 `data-density`）。
 * 主窗与各独立小窗挂载各调一次；小窗获焦时也调，主窗换肤后重开即同步。
 * 必须重读而不是复用 store 里的值——store 只在模块加载时读过一次，
 * 别的窗口改了 localStorage 本窗不会自动更新（§6.6）。
 */
export function initTheme(): void {
  useThemeStore.getState().applyTheme(readTheme());
  try {
    const density = localStorage.getItem(LS_DENSITY);
    if (density) document.documentElement.setAttribute('data-density', density);
  } catch {
    // 忽略隐私模式等存储异常
  }
}
