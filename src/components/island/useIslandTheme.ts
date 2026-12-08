/** 状态岛各窗口共用的主题同步:与主窗共用 localStorage,主窗切换时实时跟随。 */
import { useEffect } from 'react';

import { THEMES, useThemeStore, type ThemeKey } from '../../stores/theme';

export function useIslandTheme() {
  useEffect(() => {
    const t = useThemeStore.getState();
    t.applyTheme(t.theme);
    document.documentElement.classList.add('island-window');
    document.body.classList.add('island-window');
    const onStorage = (e: StorageEvent) => {
      const next = e.newValue as ThemeKey | null;
      if (e.key === 'metaagent.theme' && next && THEMES.some((x) => x.key === next)) {
        useThemeStore.getState().applyTheme(next);
      }
    };
    window.addEventListener('storage', onStorage);
    return () => {
      window.removeEventListener('storage', onStorage);
      document.documentElement.classList.remove('island-window');
      document.body.classList.remove('island-window');
    };
  }, []);
}
