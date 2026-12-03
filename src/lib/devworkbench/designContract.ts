//! M5/M6 DesignContract(§8.5)—— 页面任务的最小设计契约。
//!
//! 目的不是"给模型加一句请好看点",而是让页面任务带可验收的结构:
//! 目标 / 核心操作 / 信息层级 / 结构 / 四态 / 令牌 / 视口 / 可访问性 / 验收清单。
//!
//! 数据来源:助手输出里的 ```design-contract JSON 围栏(与 dev-plan 同一机制)。
//! 缺字段不猜:校验不通过就明确列出缺什么。

export interface DesignContract {
  goal: string;
  core_actions: string[];
  hierarchy: string[];
  structure: string[];
  /** 空 / 加载 / 错误 / 成功 等状态 */
  states: string[];
  /** 颜色、字号、间距、圆角、动效令牌说明 */
  tokens: string[];
  /** 桌面 / 窄窗 / 移动 视口行为 */
  viewports: string[];
  a11y: string[];
  acceptance: string[];
}

const FENCE = /```design-contract\s*([\s\S]*?)```/g;

function asStrings(v: unknown): string[] {
  return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string' && x.trim().length > 0) : [];
}

/** 解析最后一个合法的 design-contract 围栏;结构不完整返回 null。 */
export function parseDesignContract(text: string): DesignContract | null {
  if (!text || !text.includes('design-contract')) return null;
  const blocks = [...text.matchAll(FENCE)];
  for (let i = blocks.length - 1; i >= 0; i--) {
    let obj: unknown;
    try {
      obj = JSON.parse(blocks[i][1]);
    } catch {
      continue;
    }
    if (!obj || typeof obj !== 'object') continue;
    const o = obj as Record<string, unknown>;
    const goal = typeof o.goal === 'string' ? o.goal.trim() : '';
    if (!goal) continue;
    const contract: DesignContract = {
      goal,
      core_actions: asStrings(o.core_actions),
      hierarchy: asStrings(o.hierarchy),
      structure: asStrings(o.structure),
      states: asStrings(o.states),
      tokens: asStrings(o.tokens),
      viewports: asStrings(o.viewports),
      a11y: asStrings(o.a11y),
      acceptance: asStrings(o.acceptance),
    };
    if (validateDesignContract(contract).length > 0) continue;
    return contract;
  }
  return null;
}

/** 校验契约:缺哪一项就说哪一项,不补默认值。 */
export function validateDesignContract(c: Partial<DesignContract>): string[] {
  const problems: string[] = [];
  if (!c.goal || !c.goal.trim()) problems.push('缺少页面目标');
  if (!c.core_actions || c.core_actions.length === 0) problems.push('缺少核心操作');
  if (!c.states || c.states.length === 0) problems.push('缺少空/加载/错误/成功状态');
  if (!c.acceptance || c.acceptance.length === 0) problems.push('缺少可验收清单');
  return problems;
}
