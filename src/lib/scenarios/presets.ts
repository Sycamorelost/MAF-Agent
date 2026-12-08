//! R1 三类大项目场景预设 —— 预设 + 技能(Agent 模板) + 待办模板 + 产物清单。
//!
//! 预设是一份数据,不绑定 UI:应用时只写待办、记住产物要求并给出开场提示,
//! 具体执行仍由 Agent 完成,避免出现第三套任务状态。

import type { DeliveryCategory } from '../devworkbench/deliveryChecklist';

export type ScenarioId = 'homework' | 'report' | 'research';

export interface ScenarioPreset {
  id: ScenarioId;
  title: string;
  summary: string;
  /** 建议的 Agent 模板 id(真实存在于 agents/builtin.rs) */
  agent: string;
  /** 应用时写入的待办(按顺序) */
  todos: string[];
  /** 必备产物类别 */
  deliverables: DeliveryCategory[];
  /** 开场提示:粘贴到输入框即可开始 */
  kickoff: string;
}

export const SCENARIOS: ScenarioPreset[] = [
  {
    id: 'homework',
    title: '大作业',
    summary: '需求澄清 → 计划 → 实现 → 自测 → 运行说明 → 报告 → 答辩提纲',
    agent: 'coder',
    todos: [
      '澄清需求与验收标准(写入 DevPlan)',
      '制定计划并确认不可触碰范围',
      '实现核心功能,按任务更新进度',
      '自测:类型检查 / 测试 / 构建',
      '补运行说明(依赖、启动命令、端口)',
      '写课程报告并附关键截图',
      '准备答辩提纲与演示步骤',
    ],
    deliverables: ['source', 'readme', 'run', 'screenshot', 'report'],
    kickoff:
      '这是一个大作业。先只做只读调查,输出 ```dev-plan 计划(含验收标准与不可触碰范围),等我批准后再实现。交付需要:源码、README、运行方式、截图、报告。',
  },
  {
    id: 'report',
    title: '汇报',
    summary: '材料收集 → 金字塔结构 → 图表 → 演示稿 → 讲稿',
    agent: 'report-writer',
    todos: [
      '收集材料与数据,列出待确认项',
      '用金字塔结构确定结论与分论点',
      '为每个论点准备一张图表(编号从 1 开始)',
      '生成 HTML 演示稿或长图',
      '写讲稿并核对页数与时长',
      '核对数据可追溯(每个数字有来源)',
    ],
    deliverables: ['report', 'screenshot', 'data'],
    kickoff:
      '这是一个汇报任务。先给出金字塔结构(结论在前),再逐页安排图表;每页只讲一个结论,数据必须能追溯到来源。最后交付演示稿与讲稿。',
  },
  {
    id: 'research',
    title: '研究',
    summary: '问题 → 多源检索 → 证据表 → 综述 → 引用 → 图表',
    agent: 'deep-researcher',
    todos: [
      '明确研究问题与边界',
      '多源检索并记录来源(标题/链接/日期)',
      '填写证据表:每条论点对应来源',
      '写综述,正文用 [n] 强制引用证据',
      '为关键结论准备图表',
      '统一引用格式并交叉核验',
    ],
    deliverables: ['report', 'data', 'readme'],
    kickoff:
      '这是一个研究任务。请先建立证据表(论点 / 来源 / 链接),综述正文必须用 [n] 引用证据,不允许出现没有来源的结论。',
  },
];

export function findScenario(id: string): ScenarioPreset | null {
  return SCENARIOS.find((s) => s.id === id) ?? null;
}
