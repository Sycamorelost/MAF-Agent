/**
 * Skill / Agent prompt 三维质量门禁(借鉴 AAS skill-score)。
 * 新增 skill 入库前过此门禁;低质 prompt 给 flags 并提示。
 * 三维:metadata(完整性 30%)/ documentation(清晰度 40%)/ security(风险模式 30%)。
 */

export interface SkillScore {
  metadata: number; // 0-100
  documentation: number; // 0-100
  security: number; // 0-100
  total: number; // 加权总分
  flags: string[]; // 风险模式码
  passed: boolean;
}

/** 安全风险模式(借鉴 SEC001 等) */
const SECURITY_PATTERNS: { code: string; match: RegExp }[] = [
  { code: 'SEC001_DANGEROUS_CMD', match: /rm\s+-rf|del\s+\/s|format\s|mkfs/i },
  { code: 'SEC002_EXTERNAL_FETCH', match: /curl\s+.*\|.*(sh|bash)|wget\s+.*\|.*sh/i },
  { code: 'SEC003_HARDCODED_KEY', match: /(api[_-]?key|token|secret|password)\s*[:=]\s*['"][a-zA-Z0-9]{16,}['"]/i },
  { code: 'SEC004_DISABLE_TLS', match: /(ssl|tls).*verify.*false|NODEPS|insecure/i },
];

/** 元数据完整性检查 */
function scoreMetadata(content: string): number {
  let score = 0;
  if (content.includes('你是')) score += 20; // 角色定位
  if (content.includes('## ') || content.includes('# ')) score += 20; // 有标题结构
  if (content.includes('边界') || content.includes('边界') || content.includes('拒绝') || content.includes('不做')) score += 20; // 有边界声明
  if (content.includes('示例') || content.includes('Example') || content.includes('示例')) score += 20; // 有示例
  if (content.length > 200) score += 20; // 非空壳
  return Math.min(100, score);
}

/** 文档清晰度检查 */
function scoreDocumentation(content: string): number {
  let score = 0;
  const lines = content.split('\n');
  if (lines.length > 10) score += 25; // 非一行
  if (content.includes('```')) score += 25; // 有代码块
  if (content.match(/[。？!]/) || content.includes('.')) score += 25; // 有完整句子
  if (!content.includes('TODO') && !content.includes('FIXME')) score += 25; // 无悬空注释
  return Math.min(100, score);
}

/** 安全风险检查(0 分=高风险,100 分=安全) */
function scoreSecurity(content: string): { score: number; flags: string[] } {
  const flags: string[] = [];
  for (const p of SECURITY_PATTERNS) {
    if (p.match.test(content)) flags.push(p.code);
  }
  return { score: flags.length === 0 ? 100 : Math.max(0, 100 - flags.length * 25), flags };
}

/** 对 skill/agent prompt 内容做质量评分 */
export function evaluateSkill(content: string): SkillScore {
  const metadata = scoreMetadata(content);
  const documentation = scoreDocumentation(content);
  const { score: security, flags } = scoreSecurity(content);
  const total = Math.round(metadata * 0.3 + documentation * 0.4 + security * 0.3);
  return {
    metadata,
    documentation,
    security,
    total,
    flags,
    passed: total >= 60 && flags.length === 0,
  };
}

/** 生成人类可读的评估报告 */
export function formatSkillReport(name: string, score: SkillScore): string {
  const lines = [
    `Skill 质量评估: ${name}`,
    `  metadata(${Math.round(score.metadata)}%) | documentation(${Math.round(score.documentation)}%) | security(${Math.round(score.security)}%)`,
    `  加权总分: ${score.total}`,
  ];
  if (score.flags.length > 0) {
    lines.push(`  安全风险: ${score.flags.join(', ')}`);
  }
  lines.push(score.passed ? '  结果: 通过' : '  结果: 不通过');
  return lines.join('\n');
}
