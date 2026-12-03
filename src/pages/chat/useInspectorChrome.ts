//! 会话头检查器按钮的 chrome:分屏内直接开合检查器面板;
//! 单会话页则切到工作区,以「会话 + 检查器」两栏打开。

import { useMemo } from 'react';
import { useNavigate } from 'react-router-dom';

import { useWorkspaceStore } from '../../stores/workspace';

export function useInspectorChrome(
  sessionId: string | undefined,
  inspectorOpen: boolean,
  onToggleInspector?: () => void,
) {
  const nav = useNavigate();
  return useMemo(
    () => ({
      inspectorOpen,
      onToggleInspector: () => {
        if (onToggleInspector) {
          onToggleInspector();
          return;
        }
        if (!sessionId) return;
        if (useWorkspaceStore.getState().openInspectorForSession(sessionId)) {
          void nav('/workspace');
        }
      },
    }),
    [inspectorOpen, onToggleInspector, sessionId, nav],
  );
}
