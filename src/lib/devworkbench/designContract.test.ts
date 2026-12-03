//! DesignContract 冻结测试:缺字段必须被明确拒绝,合法契约解析稳定。

import { describe, expect, it } from 'vitest';
import { parseDesignContract, validateDesignContract } from './designContract';

const sample = {
  goal: '让用户在 3 步内完成导入',
  core_actions: ['选择文件', '预览', '提交'],
  hierarchy: ['主标题', '导入卡', '历史列表'],
  structure: ['AppShell', 'ImportCard', 'HistoryList'],
  states: ['空:提示拖入文件', '加载:骨架屏', '错误:文件名与原因', '成功:回到列表'],
  tokens: ['颜色复用 --brand', '字号 --font-body', '间距 8 的倍数'],
  viewports: ['桌面:双列', '窄窗:单列', '移动:隐藏侧栏'],
  a11y: ['Tab 可达', '对比度 ≥4.5', '支持减少动效'],
  acceptance: ['截图:桌面/窄窗', '键盘可完成导入'],
};

const fence = (obj: unknown) => '```design-contract\n' + JSON.stringify(obj) + '\n```';

describe('validateDesignContract', () => {
  it('缺核心操作/状态/验收清单时报错', () => {
    const problems = validateDesignContract({ goal: 'x' });
    expect(problems).toContain('缺少核心操作');
    expect(problems).toContain('缺少空/加载/错误/成功状态');
    expect(problems).toContain('缺少可验收清单');
  });

  it('缺目标时报错', () => {
    expect(validateDesignContract({ ...sample, goal: '  ' })).toContain('缺少页面目标');
  });

  it('完整契约没有问题', () => {
    expect(validateDesignContract(sample)).toEqual([]);
  });
});

describe('parseDesignContract', () => {
  it('解析最后一个合法围栏', () => {
    const text = fence({ ...sample, goal: '旧目标' }) + '\n中间文本\n' + fence(sample);
    expect(parseDesignContract(text)?.goal).toBe(sample.goal);
  });

  it('校验不通过的围栏直接忽略(不出半截契约)', () => {
    const text = fence({ goal: '不完整' });
    expect(parseDesignContract(text)).toBeNull();
  });

  it('JSON 损坏时返回 null,不抛错', () => {
    const text = '```design-contract\n{ not json\n```';
    expect(parseDesignContract(text)).toBeNull();
  });

  it('没有围栏时返回 null', () => {
    expect(parseDesignContract('普通回答')).toBeNull();
  });
});
