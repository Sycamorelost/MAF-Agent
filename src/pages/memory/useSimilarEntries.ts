import { useCallback, useState } from 'react';
import * as ipc from '../../lib/ipc';
import type { MemoryScope } from '../../lib/ipc';

/**
 * A2:相似条目提示(同作用域 + 同 kind + 高重合)。
 *
 * 只产出「条目 id → 对方标题」的映射供列表标注,不自动合并 —— 合并涉及语义取舍。
 * 失败静默:相似提示是增强信息,不该阻塞记忆列表与编辑。
 */
export function useSimilarEntries(scope: MemoryScope, ownerId: string, enabled: boolean) {
  const [similar, setSimilar] = useState<Record<number, string[]>>({});

  const loadSimilar = useCallback(async () => {
    if (!enabled) {
      setSimilar({});
      return;
    }
    try {
      const pairs = await ipc.memorySimilar(scope, ownerId);
      const map: Record<number, string[]> = {};
      for (const p of pairs) {
        (map[p.a_id] ??= []).push(p.b_title || `#${p.b_id}`);
        (map[p.b_id] ??= []).push(p.a_title || `#${p.a_id}`);
      }
      setSimilar(map);
    } catch {
      setSimilar({});
    }
  }, [enabled, scope, ownerId]);

  return { similar, loadSimilar };
}
