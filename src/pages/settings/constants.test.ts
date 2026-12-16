import { describe, expect, it } from 'vitest';
import { LEGACY_TAB_IDS, NAV, NEW_TAB_IDS } from './constants';

const ids = NAV.flatMap((g) => g.items.map((it) => it.id));

describe('设置导航（按功能域分组）', () => {
  it('按 5 个功能域分组', () => {
    expect(NAV.map((g) => g.grp)).toEqual([
      '模型与能力',
      '检索与扩展',
      '学术与写作',
      '界面与交互',
      '系统与数据',
    ]);
  });

  it('每组项数均衡（2~5 项，不再出现垃圾桶组）', () => {
    for (const g of NAV) {
      expect(g.items.length).toBeGreaterThanOrEqual(2);
      expect(g.items.length).toBeLessThanOrEqual(5);
    }
  });

  it('界面类配置不与内容类混组（外观/导航不落在学术写作组）', () => {
    const ui = NAV.find((g) => g.grp === '界面与交互');
    expect(ui?.items.map((it) => it.id)).toEqual(['appearance', 'navmenu']);
    const academic = NAV.find((g) => g.grp === '学术与写作');
    expect(academic?.items.map((it) => it.id)).not.toContain('appearance');
  });

  it('旧 tab id 一个都不少（?tab= 旧链接兼容）', () => {
    for (const id of LEGACY_TAB_IDS) {
      expect(ids).toContain(id);
    }
  });

  it('新增 tab 全部登记，且 id 不重复', () => {
    for (const id of NEW_TAB_IDS) {
      expect(ids).toContain(id);
    }
    expect(new Set(ids).size).toBe(ids.length);
  });
});
