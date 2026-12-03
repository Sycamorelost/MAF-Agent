import { useMemo } from 'react';

import { useProvidersStore } from '../../stores/providers';
import { resolveSessionModel, type ModelRef } from './sessionModel';

/**
 * 本面板生效模型:优先会话记录的 model_id,缺失/失效时回退全局选择。
 * 多面板并行时各面板按自己的会话模型发送,不互相覆盖。
 */
export function useEffectiveModel(modelId: string | null | undefined): ModelRef | null {
  const current = useProvidersStore((s) => s.current);
  const templates = useProvidersStore((s) => s.templates);
  const hasKey = useProvidersStore((s) => s.hasKey);
  return useMemo(
    () => resolveSessionModel(modelId ?? null, templates, hasKey) ?? current,
    [modelId, templates, hasKey, current],
  );
}
