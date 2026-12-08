//! R2 结构化大纲 —— 章节树节点与纯函数操作。
//!
//! 树用「扁平数组 + level」表示:界面缩进即可,存 localStorage 也简单。
//! 锁定的章节不允许删除/移动,避免写正文时结构被误改。

export type OutlineLevel = 1 | 2 | 3;

export interface OutlineNode {
  id: string;
  title: string;
  level: OutlineLevel;
  locked: boolean;
  /** 关联的助手消息 id(可空) */
  messageId: number | null;
  /** 关联的产物路径(可空) */
  deliverablePath: string | null;
}

let seq = 0;

export function newOutlineNode(title: string, level: OutlineLevel = 1): OutlineNode {
  seq += 1;
  return {
    id: `o-${Date.now().toString(36)}-${seq}`,
    title: title.trim() || '未命名章节',
    level,
    locked: false,
    messageId: null,
    deliverablePath: null,
  };
}

/** 在 afterId 之后插入;afterId 为空时追加到末尾。 */
export function insertNode(nodes: OutlineNode[], node: OutlineNode, afterId?: string | null): OutlineNode[] {
  if (!afterId) return [...nodes, node];
  const at = nodes.findIndex((n) => n.id === afterId);
  if (at < 0) return [...nodes, node];
  return [...nodes.slice(0, at + 1), node, ...nodes.slice(at + 1)];
}

export function updateNode(
  nodes: OutlineNode[],
  id: string,
  patch: Partial<Pick<OutlineNode, 'title' | 'level' | 'locked' | 'messageId' | 'deliverablePath'>>,
): OutlineNode[] {
  return nodes.map((n) => (n.id === id ? { ...n, ...patch } : n));
}

export function removeNode(nodes: OutlineNode[], id: string): OutlineNode[] {
  const target = nodes.find((n) => n.id === id);
  if (!target || target.locked) return nodes;
  return nodes.filter((n) => n.id !== id);
}

/** 上下移动;锁定节点与越界时原样返回。 */
export function moveNode(nodes: OutlineNode[], id: string, dir: -1 | 1): OutlineNode[] {
  const at = nodes.findIndex((n) => n.id === id);
  if (at < 0 || nodes[at].locked) return nodes;
  const to = at + dir;
  if (to < 0 || to >= nodes.length) return nodes;
  // 只允许在同级内移动:跨级会破坏树结构
  if (nodes[to].level !== nodes[at].level) return nodes;
  const next = [...nodes];
  [next[at], next[to]] = [next[to], next[at]];
  return next;
}

/** 章节号:按同级出现顺序生成 1 / 1.1 / 1.1.1。 */
export function outlineNumbering(nodes: OutlineNode[]): Map<string, string> {
  const counters = [0, 0, 0];
  const out = new Map<string, string>();
  for (const n of nodes) {
    const idx = n.level - 1;
    counters[idx] += 1;
    for (let i = idx + 1; i < counters.length; i++) counters[i] = 0;
    out.set(n.id, counters.slice(0, idx + 1).join('.'));
  }
  return out;
}

/** 导出为 Markdown 标题行,便于粘贴给模型或写进报告。 */
export function outlineMarkdown(nodes: OutlineNode[]): string {
  const nums = outlineNumbering(nodes);
  return nodes.map((n) => `${'#'.repeat(n.level)} ${nums.get(n.id) ?? ''} ${n.title}`.trim()).join('\n');
}

export interface OutlineStats {
  total: number;
  locked: number;
  linked: number;
}

export function outlineStats(nodes: OutlineNode[]): OutlineStats {
  return {
    total: nodes.length,
    locked: nodes.filter((n) => n.locked).length,
    linked: nodes.filter((n) => n.messageId != null || n.deliverablePath).length,
  };
}
