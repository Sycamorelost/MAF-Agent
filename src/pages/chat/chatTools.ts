import type { AgentTemplate, ChatMode, ReasoningCapability, ToolDef } from '../../lib/ipc';
import { mcpCollectTools } from '../../lib/ipc/mcp';

/** 按运行模式决定思考参数:Chat 固定标准(medium),Task 固定最大(ultra)。
 *  模型不支持思考 → null(后端能力门控二次兜底)。 */
export function resolveReasoningEffort(
  thinkCap: ReasoningCapability | null,
  mode: ChatMode,
): string | null {
  if (!thinkCap?.enabled) return null;
  return mode === 'task' ? 'ultra' : 'medium';
}

/** 收集本次可用的 MCP 工具定义(后端按会话预设裁剪;再按智能体工具策略过滤;空则返回 undefined 表示不启用工具调用)。 */
export async function collectSessionTools(
  agent: AgentTemplate | null,
  sessionId?: string,
): Promise<ToolDef[] | undefined> {
  // Phase 5e:收集已启用 MCP server 的工具定义;空则不启用工具调用(行为不变)
  let tools: ToolDef[] | undefined;
  try {
    let collected = await mcpCollectTools(sessionId);
    // 保留过滤前的全集:M3 强制把 skill_load/skill_list 加回去时要从原集中取定义
    const originalAll = collected;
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
