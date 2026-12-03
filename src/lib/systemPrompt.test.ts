import { describe, it, expect } from 'vitest';
import {
  withBase,
  withProtocol,
  DEFAULT_SYSTEM_PROMPT,
  BASE_IDENTITY,
  BASE_PHYSICAL_CONTRACT,
  BASE_REASONING_PROTOCOL,
  CONTRACT_MARK,
  REASONING_MARK,
} from './systemPrompt';

const FULL = `${DEFAULT_SYSTEM_PROMPT}\n\n${BASE_IDENTITY}\n\n${BASE_PHYSICAL_CONTRACT}\n\n${BASE_REASONING_PROTOCOL}`;

describe('withBase(R3 分层)', () => {
  it('空核心提示回退:默认人格 + 身份锚 + 物理契约 + 推理协议', () => {
    expect(withBase('')).toBe(FULL);
  });

  it('纯空白核心提示同样回退默认', () => {
    expect(withBase('   \n ')).toBe(FULL);
  });

  it('自定义核心提示(智能体人格)追加身份锚、物理契约与推理协议', () => {
    const out = withBase('你是翻译助手');
    expect(out.startsWith('你是翻译助手')).toBe(true);
    expect(out).toContain(BASE_IDENTITY);
    expect(out).toContain(BASE_PHYSICAL_CONTRACT);
    expect(out).toContain(BASE_REASONING_PROTOCOL);
  });

  it('核心提示首尾空白被裁剪', () => {
    const out = withBase('  你是翻译助手  ');
    expect(out.startsWith('你是翻译助手')).toBe(true);
  });

  it('已包含物理契约标记时只追加推理协议', () => {
    const core = `自定义前缀\n\n${BASE_PHYSICAL_CONTRACT}`;
    expect(withBase(core)).toBe(`${core}\n\n${BASE_REASONING_PROTOCOL}`);
  });

  it('已包含推理协议时不重复追加(原样返回)', () => {
    const core = `自定义前缀\n\n${BASE_REASONING_PROTOCOL}`;
    expect(withBase(core)).toBe(core);
  });

  it('物理契约只保留物理事实:不含人格化身份句', () => {
    expect(BASE_PHYSICAL_CONTRACT).toContain(CONTRACT_MARK);
    expect(BASE_PHYSICAL_CONTRACT).toContain('连续失败 3 次');
    expect(BASE_PHYSICAL_CONTRACT).not.toContain('你是');
  });

  it('身份锚只声明运行环境与不冒充,不抢智能体角色(R3-D 合并)', () => {
    expect(BASE_IDENTITY).not.toMatch(/你是.*助手/);
    expect(BASE_IDENTITY).toContain('以当前智能体设定为准');
  });

  it('Base 层规模受控:契约 ≤ 1900 字符(含工程交付门禁)', () => {
    expect(BASE_PHYSICAL_CONTRACT.length).toBeLessThanOrEqual(1900);
  });

  it('所有项目开发任务共享文档、测试、复用、解耦和验收门禁', () => {
    for (const rule of [
      '开发文档→冻结测试→解耦实现→专项测试→全仓回归→实机验收',
      '优先复用项目现有模块、依赖、工具链与设计体系',
      '禁止重复造轮子',
      '新文件 ≤400 行 / 24KB',
      '未运行、环境缺失和人工待验',
    ]) {
      expect(BASE_PHYSICAL_CONTRACT).toContain(rule);
    }
  });

  it('报告质量契约:结论先行、主张可追溯、口径一致、图表与引用规范、成稿自检', () => {
    expect(BASE_PHYSICAL_CONTRACT).toContain('结论先行');
    expect(BASE_PHYSICAL_CONTRACT).toContain('主张可追溯');
    expect(BASE_PHYSICAL_CONTRACT).toContain('口径一致');
    expect(BASE_PHYSICAL_CONTRACT).toContain('图表规范');
    expect(BASE_PHYSICAL_CONTRACT).toContain('GB/T 7714');
    expect(BASE_PHYSICAL_CONTRACT).toContain('成稿自检');
  });
});

describe('推理协议(P0-4 / P1-2)', () => {
  it('以「问题导向」为标记,并约束不以检索到的答案起步', () => {
    expect(BASE_REASONING_PROTOCOL).toContain(REASONING_MARK);
    expect(BASE_REASONING_PROTOCOL).toContain('不得以检索到的「答案」为起点');
  });

  it('选择题要求先列约束、逐项判定,再定案复核', () => {
    expect(BASE_REASONING_PROTOCOL).toContain('### 选择题');
    expect(BASE_REASONING_PROTOCOL).toContain('逐项判定');
    expect(BASE_REASONING_PROTOCOL).toContain('复核');
    expect(BASE_REASONING_PROTOCOL).toContain('反向要求');
  });

  it('冲突/单源/来源不足都要显式表达,并含成稿前自检', () => {
    expect(BASE_REASONING_PROTOCOL).toContain('单一来源');
    expect(BASE_REASONING_PROTOCOL).toContain('来源不足');
    expect(BASE_REASONING_PROTOCOL).toContain('来源冲突');
    expect(BASE_REASONING_PROTOCOL).toContain('成稿前自检');
  });

  it('协议规模受控:≤ 1100 字符', () => {
    expect(BASE_REASONING_PROTOCOL.length).toBeLessThanOrEqual(1100);
  });
});

describe('withProtocol(兼容别名)', () => {
  it('等价于 withBase(core)', () => {
    expect(withProtocol('你是翻译助手')).toBe(withBase('你是翻译助手'));
  });
});
