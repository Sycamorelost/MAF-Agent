import type { AgentTemplate, ChatMode, ReasoningCapability, ToolDef } from '../../lib/ipc';
import { mcpCollectTools } from '../../lib/ipc/mcp';

/** 与后端 tool_spec::CHAT_TOOLS 对齐的 chat 模式工具白名单。
 *  chat 模式下只保留这些对话类工具;fs 写盘、shell 执行、skill 加载等本机工具不注入(省 token)。
 *  后端 mode_gate 执行层仍有兜底,这里是提示层裁剪(双保险)。
 *  极简模式:纯闲聊只留 present + get_now,其余按需启用。 */
const CHAT_TOOL_WHITELIST = new Set([
  'get_now',
  'present',
]);

/** chat 模式按需启用的扩展工具(用户明确要求时才注入)。
 *  默认闲聊不注入,避免 schema token 浪费。
 *  保留为后续按需开关的白名单,当前未直接使用。 */
// const CHAT_TOOL_EXTENDED = new Set([
//   'request_user_decision',
//   'todo_write',
//   'todo_read',
//   'skill_load',
//   'skill_list',
//   'tool_load',
//   'web_search',
//   'web_fetch',
//   'doc_search',
//   'doc_read',
//   'doc_list',
//   'memory_search',
//   'memory_list',
//   'memory_upsert',
//   'memory_delete',
//   'memory_relation_upsert',
//   'memory_promote',
// ]);

/** 按运行模式决定思考参数:Chat 降为 low(闲聊不烧思考 token),Task 保持 ultra。
 *  模型不支持思考 → null(后端能力门控二次兜底)。 */
export function resolveReasoningEffort(
  thinkCap: ReasoningCapability | null,
  mode: ChatMode,
): string | null {
  if (!thinkCap?.enabled) return null;
  return mode === 'task' ? 'ultra' : 'low';
}

/** 收集本次可用的 MCP 工具定义(后端按会话预设裁剪;再按智能体工具策略过滤;空则返回 undefined 表示不启用工具调用)。
 *  双流程:chat 模式额外按能力白名单裁剪,只留对话类工具,不注入本机工具 schema。 */
export async function collectSessionTools(
  agent: AgentTemplate | null,
  sessionId?: string,
  mode: ChatMode = 'chat',
): Promise<ToolDef[] | undefined> {
  // Phase 5e:收集已启用 MCP server 的工具定义;空则不启用工具调用(行为不变)
  let tools: ToolDef[] | undefined;
  try {
    let collected = await mcpCollectTools(sessionId);
    // 保留过滤前的全集:M3 强制把 skill_load/skill_list 加回去时要从原集中取定义
    const originalAll = collected;
    // 双流程第一步:chat 模式先按对话类白名单裁剪(剔除本机工具,省 schema token)
    // 这一步在 agent.tool_policy 之前,确保 chat 模式不会把本机工具放行
    if (mode === 'chat') {
      collected = collected.filter((t) => CHAT_TOOL_WHITELIST.has(t.function.name));
    }
    // 智能体工具策略(R3 A6):null=继承全局;空数组=禁用工具;列表=仅允许名单内工具
    const allow = agent?.tool_policy ?? null;
    if (allow) {
      const names = new Set(allow);
      collected = collected.filter((t) => names.has(t.function.name));
      // H2 修复:仅当白名单非空且系统提示已注入 Skills 索引时,才把 skill_load/skill_list 加回。
      // 白名单为空数组(用户明确禁用所有工具)时不强制加回,尊重用户意图。
      if (allow.length > 0 && collected.some((t) => t.function.name === 'skill_list')) {
        const forced = (mcpAll: ToolDef[]) =>
          mcpAll.filter((t) => t.function.name === 'skill_load' || t.function.name === 'skill_list');
        const forceNames = new Set(collected.map((t) => t.function.name));
        for (const t of forced(originalAll)) {
          if (!forceNames.has(t.function.name)) collected.push(t);
        }
      }
    }
    if (collected.length > 0) tools = collected;
  } catch {
    /* MCP 未配置/未启动 —— 静默降级 */
  }
  return tools;
}
