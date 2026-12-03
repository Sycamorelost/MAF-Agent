/**
 * 工作区分栏定义(纯数据 + 纯函数)。
 *
 * 6 种布局与设计稿一致:单栏 / 双栏 / 三栏 / 一大两小 / 2×2 / 六格。
 * 每个格子可以放「会话」或「文件阅读器」,由 panes.ts 决定内容。
 */

export type LayoutId = 'single' | 'split' | 'triple' | 'main-side' | 'grid4' | 'six';

export interface LayoutDef {
  id: LayoutId;
  label: string;
  columns: string;
  rows: string;
  /** 区域名矩阵:同名区域跨行/跨列合并(对应 grid-template-areas) */
  areas: string[][];
}

export const LAYOUTS: LayoutDef[] = [
  { id: 'single', label: '单栏', columns: '1fr', rows: '1fr', areas: [['a']] },
  { id: 'split', label: '双栏', columns: '1fr 1fr', rows: '1fr', areas: [['a', 'b']] },
  { id: 'triple', label: '三栏', columns: '1fr 1fr 1fr', rows: '1fr', areas: [['a', 'b', 'c']] },
  {
    id: 'main-side',
    label: '一大两小',
    columns: '1.6fr 1fr',
    rows: '1fr 1fr',
    areas: [['a', 'b'], ['a', 'c']],
  },
  {
    id: 'grid4',
    label: '2×2',
    columns: '1fr 1fr',
    rows: '1fr 1fr',
    areas: [['a', 'b'], ['c', 'd']],
  },
  {
    id: 'six',
    label: '六格',
    columns: '1fr 1fr 1fr',
    rows: '1fr 1fr',
    areas: [['a', 'b', 'c'], ['d', 'e', 'f']],
  },
];

export const DEFAULT_LAYOUT: LayoutId = 'single';

export function layoutById(id: string | null | undefined): LayoutDef {
  return LAYOUTS.find((l) => l.id === id) ?? LAYOUTS.find((l) => l.id === DEFAULT_LAYOUT)!;
}

/** 格名列表(按阅读顺序去重);面板下标与之对应。 */
export function cellsOf(layout: LayoutDef): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const row of layout.areas) {
    for (const name of row) {
      if (seen.has(name)) continue;
      seen.add(name);
      out.push(name);
    }
  }
  return out;
}

/** grid-template-areas 字符串。 */
export function gridAreas(layout: LayoutDef): string {
  return layout.areas.map((row) => `"${row.join(' ')}"`).join(' ');
}

/** 需要更多格子时的下一档布局(已是最大则原样返回)。 */
export function nextLayoutWithMore(layout: LayoutId): LayoutId {
  switch (layout) {
    case 'single': return 'split';
    case 'split': return 'triple';
    case 'triple': return 'grid4';
    case 'main-side': return 'grid4';
    case 'grid4': return 'six';
    default: return 'six';
  }
}

/** 布局缩略图矩形(0..width / 0..height 的分数坐标),供 SVG 图标复用同一份区域定义。 */
export interface CellRect {
  name: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

export function rectsOf(layout: LayoutDef, width = 16, height = 12, gap = 1.4): CellRect[] {
  const rows = layout.areas.length;
  const cols = Math.max(...layout.areas.map((r) => r.length));
  const cw = (width - gap * (cols - 1)) / cols;
  const ch = (height - gap * (rows - 1)) / rows;
  const spans = new Map<string, { r0: number; r1: number; c0: number; c1: number }>();
  layout.areas.forEach((row, r) => {
    row.forEach((name, c) => {
      const cur = spans.get(name);
      if (!cur) {
        spans.set(name, { r0: r, r1: r, c0: c, c1: c });
      } else {
        cur.r0 = Math.min(cur.r0, r);
        cur.r1 = Math.max(cur.r1, r);
        cur.c0 = Math.min(cur.c0, c);
        cur.c1 = Math.max(cur.c1, c);
      }
    });
  });
  return [...spans.entries()].map(([name, s]) => ({
    name,
    x: s.c0 * (cw + gap),
    y: s.r0 * (ch + gap),
    w: (s.c1 - s.c0 + 1) * cw + (s.c1 - s.c0) * gap,
    h: (s.r1 - s.r0 + 1) * ch + (s.r1 - s.r0) * gap,
  }));
}
