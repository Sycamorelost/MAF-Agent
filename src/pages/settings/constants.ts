import { type ComponentType } from 'react';
import * as ipc from '../../lib/ipc';
import {
  IconBot,
  IconBrain,
  IconBug,
  IconChat,
  IconChart,
  IconClock,
  IconFileText,
  IconFolder,
  IconGauge,
  IconGlobe,
  IconImage,
  IconLogo,
  IconNote,
  IconPlus,
  IconSettings,
  IconSparkles,
  IconWand,
} from '../../components/icons';

export const ENGINES = [
  { id: 'bocha', name: '博查 Bocha' },
  { id: 'zhipu', name: '智谱 BigModel' },
  { id: 'deepseek', name: 'DeepSeek 搜索' },
  { id: 'searxng', name: 'SearXNG' },
  { id: 'tavily', name: 'Tavily' },
];

type NavItem = { id: string; label: string; icon: ComponentType<{ size?: number }> };
type NavGroup = { grp: string; items: NavItem[] };

/**
 * 设置导航：按**功能域**分 5 组，每组职责互斥、项数均衡（2~5）。
 *
 * 分组依据是"这一项在配置什么"，而不是界面所在的场景：
 * - 模型与能力：配置模型/智能体/记忆/媒体这些 AI 能力本身
 * - 检索与扩展：配置检索通道与外部能力接入（搜索/MCP/Skills/自动化）
 * - 学术与写作：配置写作与笔记的内容规则
 * - 界面与交互：配置界面外观与导航结构（不涉及内容）
 * - 系统与数据：配置消耗、落盘位置、自检与产品信息
 *
 * 硬约束：**不删除任何旧 tab id**（`?tab=providers` 等旧链接全部继续可用），
 * 只调整分组与顺序；新增 tab 见 §7.2。
 */
export const NAV: NavGroup[] = [
  {
    grp: '模型与能力',
    items: [
      { id: 'providers', label: '模型服务商', icon: IconBot },
      { id: 'agents', label: '智能体管理', icon: IconWand },
      { id: 'subagents', label: '子代理注册表', icon: IconSparkles },
      { id: 'memory', label: '记忆管理', icon: IconBrain },
      { id: 'media', label: '媒体能力', icon: IconImage },
    ],
  },
  {
    grp: '检索与扩展',
    items: [
      { id: 'search', label: '联网搜索', icon: IconGlobe },
      { id: 'mcp', label: 'MCP 工具', icon: IconPlus },
      { id: 'skills', label: 'Skills 能力', icon: IconSparkles },
      { id: 'automation', label: '本地自动化', icon: IconClock },
    ],
  },
  {
    grp: '学术与写作',
    items: [
      { id: 'writing', label: '写作偏好', icon: IconFileText },
      { id: 'notes', label: '笔记与术语', icon: IconNote },
    ],
  },
  {
    grp: '界面与交互',
    items: [
      { id: 'appearance', label: '外观与首页', icon: IconSettings },
      { id: 'navmenu', label: '导航与桌面', icon: IconChat },
    ],
  },
  {
    grp: '系统与数据',
    items: [
      { id: 'usage', label: '用量统计', icon: IconChart },
      { id: 'storage', label: '存储位置', icon: IconFolder },
      { id: 'diagnostics', label: '诊断与索引', icon: IconBug },
      { id: 'testcov', label: '测试与覆盖率', icon: IconGauge },
      { id: 'about', label: '关于', icon: IconLogo },
    ],
  },
];

/** P4 之前的全部 tab id（兼容性守卫：任何旧链接都必须还能打开）。 */
export const LEGACY_TAB_IDS = [
  'providers',
  'memory',
  'search',
  'media',
  'automation',
  'appearance',
  'navmenu',
  'usage',
  'storage',
  'mcp',
  'skills',
  'agents',
  'about',
];

/** P4 新增 tab id。 */
export const NEW_TAB_IDS = [
  'subagents',
  'writing',
  'notes',
  'diagnostics',
  'testcov',
];

/** 导航菜单可见性开关项(对话/设置固定保留,不在此列)。 */
export const NAV_VISIBILITY: { key: string; label: string }[] = [
  { key: 'memory', label: '记忆库' },
  { key: 'knowledge', label: '知识库' },
  { key: 'attachments', label: '附件' },
];

/** 记忆注入策略选项(与 MemoryStrategy 对齐)。 */
export const MEMORY_STRATEGY_OPTIONS: { value: ipc.MemoryStrategy; label: string }[] = [
  { value: 'full', label: '全文' },
  { value: 'summary', label: '仅摘要' },
  { value: 'hybrid', label: '摘要 + 事实 + 待办' },
  { value: 'none', label: '不注入' },
];

/** 思考能力手动修正选项(v1.9.0 工作块 I;value → ReasoningCapability,auto = 清除修正回内置推断)。 */
export const THINK_CAP_OPTIONS: { value: string; label: string; cap: ipc.ReasoningCapability | null }[] = [
  { value: 'auto', label: '自动(按规则表推断)', cap: null },
  { value: 'full', label: '支持 · 可关 · 有档位', cap: { enabled: true, can_disable: true, levels: true } },
  {
    value: 'toggle',
    label: '支持 · 可关 · 仅开关',
    cap: { enabled: true, can_disable: true, levels: false },
  },
  {
    value: 'locked_levels',
    label: '支持 · 不可关 · 有档位',
    cap: { enabled: true, can_disable: false, levels: true },
  },
  {
    value: 'locked_toggle',
    label: '支持 · 不可关 · 仅开关',
    cap: { enabled: true, can_disable: false, levels: false },
  },
  { value: 'off', label: '不支持思考', cap: { enabled: false, can_disable: false, levels: false } },
];

/** ReasoningCapability → 选项 value(设置页回显用)。 */
export function capToValue(cap: ipc.ReasoningCapability | null): string {
  if (!cap) return 'auto';
  if (cap.can_disable) return cap.levels ? 'full' : 'toggle';
  return cap.levels ? 'locked_levels' : 'locked_toggle';
}

/** 数字输入 → number | null(空串/非法值视为不覆盖)。 */
export function numOrNull(v: string): number | null {
  const t = v.trim();
  if (!t) return null;
  const n = Number(t);
  return Number.isFinite(n) ? n : null;
}

/** 成本档位选项。 */
export const COST_TIER_OPTIONS = Object.entries(ipc.COST_TIER_LABEL).map(([value, label]) => ({
  value,
  label,
}));

export const CN_NUM = [
  '',
  '一',
  '二',
  '三',
  '四',
  '五',
  '六',
  '七',
  '八',
  '九',
  '十',
  '十一',
  '十二',
  '十三',
  '十四',
  '十五',
];
