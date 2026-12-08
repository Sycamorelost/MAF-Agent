//! R2 大纲操作的冻结测试:插入顺序、编号、锁定保护、同级移动。

import { describe, expect, it } from 'vitest';
import {
  insertNode,
  moveNode,
  newOutlineNode,
  outlineMarkdown,
  outlineNumbering,
  removeNode,
  updateNode,
} from './outline';

const n = (title: string, level: 1 | 2 | 3) => newOutlineNode(title, level);

describe('outline', () => {
  it('编号按层级生成,新增同级递增', () => {
    const a = n('一', 1);
    const b = n('一点一', 2);
    const c = n('二', 1);
    const nodes = insertNode(insertNode(insertNode([], a), b), c);
    const nums = outlineNumbering(nodes);
    expect(nums.get(a.id)).toBe('1');
    expect(nums.get(b.id)).toBe('1.1');
    expect(nums.get(c.id)).toBe('2');
  });

  it('锁定节点不可删除或移动', () => {
    const a = n('一', 1);
    const b = n('二', 1);
    const locked = updateNode([a, b], a.id, { locked: true });
    expect(removeNode(locked, a.id)).toHaveLength(2);
    expect(moveNode(locked, a.id, 1)).toBe(locked);
  });

  it('只允许同级移动', () => {
    const a = n('一', 1);
    const b = n('一之一', 2);
    expect(moveNode([a, b], b.id, -1)).toHaveLength(2);
    expect(moveNode([a, b], b.id, -1)[0].id).toBe(a.id);
  });

  it('导出 Markdown 带编号', () => {
    const a = n('背景', 1);
    const b = n('现状', 2);
    expect(outlineMarkdown([a, b])).toContain('## 1.1 现状');
  });
});
