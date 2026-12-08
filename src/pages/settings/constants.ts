import { type ComponentType } from 'react';
import * as ipc from '../../lib/ipc';
import {
  IconBot,
  IconBrain,
  IconChat,
  IconGlobe,
  IconArchive,
  IconLogo,
  IconChart,
  IconPlus,
  IconFileText,
  IconSparkles,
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

export const NAV: NavGroup[] = [
  {
    grp: '模型',
    items: [
      { id: 'providers', label: '模型服务商', icon: IconBot },
      { id: 'agents', label: '智能体管理', icon: IconSparkles },
      { id: 'memory', label: '记忆管理', icon: IconBrain },
    ],
  },
  {
    grp: '能力',
    items: [
      { id: 'search', label: '联网搜索', icon: IconGlobe },
      { id: 'media', label: '媒体能力', icon: IconSparkles },
    ],
  },
  {
    grp: '界面',
    items: [
      { id: 'appearance', label: '外观与首页', icon: IconFileText },
      { id: 'navmenu', label: '导航菜单', icon: IconChat },
    ],
  },
  {
    grp: '扩展',
    items: [{ id: 'mcp', label: 'MCP 工具', icon: IconPlus }],
  },
  {
    grp: '数据',
    items: [
      { id: 'usage', label: '用量统计', icon: IconChart },
      { id: 'storage', label: '存储位置', icon: IconArchive },
      { id: 'about', label: '关于', icon: IconLogo },
    ],
  },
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
  if (!cap.enabled) return 'off';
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
