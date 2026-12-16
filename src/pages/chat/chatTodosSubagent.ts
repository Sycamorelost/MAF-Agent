//! 子代理终态 → todo 自动推进(前端派生层,dev_plan §10.3 应用层)。
//!
//! 背景:db 层 V65 已加 todos.subagent_id / tasks.progress;后端 db::todos 是整表替换式写入,
//! 模型通过 todo_write 提交完整清单。本子模块在**展示层**派生:当子代理进入终态
//! (completed / failed / cancelled / partial)时,绑定它的 todo 自动推进状态。
//!
//! 推进规则(纯函数,便于测试):
//! - completed → todo 置 completed,解绑 subagent_id
//! - failed / cancelled → todo 回退 pending,解绑 subagent_id(不替用户判定完成)
//! - partial → todo 置 in_progress 保留绑定(仍有部分完成,等模型下一轮接管)
//!
//! 设计原则:派生结果只用于 UI 展示;db 持久化仍由模型 todo_write 整表替换接管,
//! 避免前端直接写 db 造成跨线程与一致性问题。

import type { SubagentTask } from '../../stores/subagents';
import type { TodoItem } from '../../lib/ipc/session';
import { TERMINAL_SUBAGENT_SET } from '../../lib/subagentTerminals';

/** R4:终态集合已迁移到 `lib/subagentTerminals.ts`(与 useSubagentsStore 共用同一事实源)。 */
const TERMINAL = TERMINAL_SUBAGENT_SET;

/** 把子代理终态映射到 todo 目标状态;非终态返回 null(不改动)。 */
function terminalToTodoStatus(status: string): 'completed' | 'pending' | 'in_progress' | null {
  switch (status) {
    case 'completed':
      return 'completed';
    case 'failed':
    case 'cancelled':
      return 'pending';
    case 'partial':
      return 'in_progress';
    default:
      return null;
  }
}

/**
 * 派生自动推进后的 todo 清单。
 *
 * - 只有进入终态的子代理会触发改动;非终态事件直接原样返回
 * - 只影响 todo.subagent_id === 某终态子代理 id 的行
 * - 不改变 todo 顺序、其他行的 status
 */
export function deriveAutoAdvance(
  todos: TodoItem[],
  finished: SubagentTask[],
): TodoItem[] {
  // 建索引:终态子代理 id → 目标 todo 状态
  const advance = new Map<string, 'completed' | 'pending' | 'in_progress'>();
  for (const s of finished) {
    if (!TERMINAL.has(s.status)) continue;
    const target = terminalToTodoStatus(s.status);
    if (target) advance.set(s.task_id, target);
  }
  if (advance.size === 0) return todos;

  return todos.map((t) => {
    const sa = t.subagent_id;
    if (!sa) return t;
    const target = advance.get(sa);
    if (!target) return t;
    return { ...t, status: target, subagent_id: null };
  });
}
