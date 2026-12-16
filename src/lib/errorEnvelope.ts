/**
 * 结构化错误信封(借鉴 AAS result-envelope)。
 * 把自由文本错误映射为 {code, category, message, remediation[], correlationId}。
 * 前端按 category 渲染、按 remediation 给下一步按钮。
 */

export type ErrorCategory = 'policy' | 'integrity' | 'input' | 'execution' | 'network';

export interface ToolErrorEnvelope {
  ok: false;
  code: string;
  category: ErrorCategory;
  message: string;
  remediation: { action: string; text: string }[];
  correlationId: string;
}

let _correlationCounter = 0;
function nextCorrelationId(): string {
  _correlationCounter += 1;
  return `err_${Date.now().toString(36)}_${_correlationCounter}`;
}

/** 已知错误关键词 → 结构化映射表 */
const ERROR_PATTERNS: { match: RegExp; code: string; category: ErrorCategory; remediation: { action: string; text: string }[] }[] = [
  {
    match: /chat.*mode.*denied|mode.*gate|chat.*模式.*不.*允许/i,
    code: 'MYAGENT_CHAT_MODE_DENIED',
    category: 'policy',
    remediation: [
      { action: 'switch_task', text: '切换到 Task 模式后重试' },
      { action: 'explain', text: '为什么 chat 模式不允许此操作' },
    ],
  },
  {
    match: /secret|key.*exposed|credential|密钥/i,
    code: 'MYAGENT_SECRET_BLOCKED',
    category: 'integrity',
    remediation: [
      { action: 'sanitize', text: '检查并移除密钥后重试' },
      { action: 'explain', text: '为什么密钥被拦截' },
    ],
  },
  {
    match: /mcp.*not.*configured|mcp.*未配置|MCP.*未启动/i,
    code: 'MYAGENT_MCP_UNAVAILABLE',
    category: 'execution',
    remediation: [
      { action: 'configure', text: '在设置中配置 MCP server' },
      { action: 'skip', text: '跳过此工具继续对话' },
    ],
  },
  {
    match: /timeout|超时|ECONNRESET|ETIMEDOUT/i,
    code: 'MYAGENT_NETWORK_TIMEOUT',
    category: 'network',
    remediation: [
      { action: 'retry', text: '重试' },
      { action: 'check_provider', text: '检查 Provider 连接状态' },
    ],
  },
  {
    match: /not.*found|找不到|ENOENT/i,
    code: 'MYAGENT_NOT_FOUND',
    category: 'input',
    remediation: [
      { action: 'check_path', text: '检查文件路径' },
    ],
  },
];

/** 把自由文本错误转为结构化信封;无匹配时给通用 envelope */
export function toErrorEnvelope(message: string): ToolErrorEnvelope {
  const pattern = ERROR_PATTERNS.find((p) => p.match.test(message));
  if (pattern) {
    return {
      ok: false,
      code: pattern.code,
      category: pattern.category,
      message,
      remediation: pattern.remediation,
      correlationId: nextCorrelationId(),
    };
  }
  return {
    ok: false,
    code: 'MYAGENT_UNKNOWN',
    category: 'execution',
    message,
    remediation: [{ action: 'retry', text: '重试' }, { action: 'report', text: '查看详情' }],
    correlationId: nextCorrelationId(),
  };
}

/** 按 category 给用户友好的中文标签 */
export const CATEGORY_LABELS: Record<ErrorCategory, string> = {
  policy: '策略限制',
  integrity: '安全拦截',
  input: '输入错误',
  execution: '执行失败',
  network: '网络问题',
};
