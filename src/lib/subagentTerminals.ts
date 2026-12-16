/**
 * 子代理终态集合(前端唯一事实源)。
 *
 * R4:消除 `stores/subagents.ts` 与 `pages/chat/chatTodosSubagent.ts` 各自定义
 * 终态集合的重复。所有「终态判定/终态锁定/终态→todo 推进」共用此常量。
 *
 * 终态信息最终由后端 delegate/spawn_agents 的 maf-tool 围栏 JSON 持久化;
 * 历史消息重开时 AssistantTimeline 优先解析围栏快照,live store 只在当前流式回复生效。
 */

/** 后端 AgentStatus 的终态字符串列表 —— 进入终态后前端不再接收后续事件。 */
export const TERMINAL_SUBAGENT_STATUSES: ReadonlyArray<string> = [
  'completed',
  'failed',
  'cancelled',
  'partial',
];

/** 终态集合(Set,用于 O(1) 判定)。 */
export const TERMINAL_SUBAGENT_SET: ReadonlySet<string> = new Set(
  TERMINAL_SUBAGENT_STATUSES,
);
