//! `design_check` 结果文本解析的冻结测试:字段、降级与 IPC 结果转换。

import { describe, expect, it } from 'vitest';
import {
  designCheckUrl,
  parseDesignCheck,
  viewFromAudit,
  viewWithProbe,
} from './designCheck';
import type { DesignAuditReport, ProbeReport } from './ipc/design';

const SAMPLE = `[design_check] root=D:\\work\\demo css_files=3 violations=2 shown=2 truncated=false
[violations] 文件:行 类型=值 → 修复建议
- src/app.css:12 color=#ff0000 → 改用颜色令牌 var(--color-…) | \`.a { color: #ff0000; }\`
- src/app.css:18 spacing=12px → 改用间距令牌 var(--space-…) | \`.b { padding: 12px; }\`
修复顺序:先换令牌(颜色/字号/间距/圆角),再处理结构问题;不要为了清零而删样式。
[states] 静态关键词未命中(仅提示,以真实页面四态为准)
- src/App.tsx: 缺少加载态入口(静态关键词未命中)
--- 渲染采集 ---
[probe] url=http://localhost:5173/ title=Demo
- 1280px: overflow=无 counts(buttons=3, inputs=1, headings=2, images=0) states(empty=false, loading=false, error=false, success=true)
- 420px: overflow=.hero | .nav counts(buttons=3, inputs=1, headings=2, images=0) states(empty=false, loading=false, error=false, success=true)
[console-errors] 1 条:TypeError: x is undefined || 
[a11y] critical/serious 1 项:color-contrast×2
[screenshot] outputs/screenshots/a.png
[note] 隐藏窗口不截图;需要截图时传 capture=true
[summary] {"total":2,"shown":2,"truncated":false,"by_kind":{"color":1,"spacing":1},"missing_states":1}`;

describe('parseDesignCheck', () => {
  it('解析头部、违规、四态缺口与渲染采集', () => {
    const v = parseDesignCheck(SAMPLE);
    expect(v.ok).toBe(true);
    expect(v.root).toBe('D:\\work\\demo');
    expect(v.cssFiles).toBe(3);
    expect(v.total).toBe(2);
    expect(v.byKind).toEqual({ color: 1, spacing: 1 });
    expect(v.violations).toHaveLength(2);
    expect(v.violations[0]).toMatchObject({
      file: 'src/app.css',
      line: 12,
      kind: 'color',
      value: '#ff0000',
    });
    expect(v.missingStates).toEqual(['src/App.tsx: 缺少加载态入口(静态关键词未命中)']);
    expect(v.probe?.url).toBe('http://localhost:5173/');
    expect(v.probe?.title).toBe('Demo');
    expect(v.probe?.viewports).toHaveLength(2);
    expect(v.probe?.viewports[1].overflow).toEqual(['.hero', '.nav']);
    expect(v.probe?.viewports[0].counts.buttons).toBe('3');
    expect(v.probe?.consoleErrors).toBe(1);
    expect(v.probe?.consoleSamples[0]).toContain('TypeError');
    expect(v.probe?.a11y).toContain('color-contrast×2');
    expect(v.probe?.screenshot).toBe('outputs/screenshots/a.png');
  });

  it('只有静态审计时 probe 为 null', () => {
    const v = parseDesignCheck(
      '[design_check] root=/w css_files=1 violations=0 shown=0 truncated=false\n[probe] 未提供 url:只做了静态审计',
    );
    expect(v.violations).toEqual([]);
    expect(v.probe).toBeNull();
    expect(v.total).toBe(0);
  });

  it('失败结果保留原文并标记 ok=false', () => {
    const v = parseDesignCheck('design_check 失败:目录不可用 `x`');
    expect(v.ok).toBe(false);
    expect(v.raw).toContain('design_check 失败');
  });

  it('渲染采集失败单独记录,不覆盖静态结果', () => {
    const v = parseDesignCheck(
      '[design_check] root=/w css_files=1 violations=0 shown=0 truncated=false\n[probe-error] 只允许采集本机 dev server(静态结果仍可用)',
    );
    expect(v.ok).toBe(true);
    expect(v.probeError).toContain('只允许采集本机 dev server');
  });
});

describe('IPC 结果转换', () => {
  it('静态审计结果替换违规列表并保留已有采集', () => {
    const base = parseDesignCheck(SAMPLE);
    const report: DesignAuditReport = {
      root: 'D:\\work\\demo',
      files_scanned: 4,
      violations: [
        {
          file: 'src/b.css',
          line: 3,
          kind: 'radius',
          value: '6px',
          snippet: 'border-radius: 6px;',
          hint: '改用圆角令牌 var(--radius-…)',
        },
      ],
      summary: { total: 1, radius: 1 },
      missing_states: [],
      truncated: false,
    };
    const v = viewFromAudit(report, base);
    expect(v.total).toBe(1);
    expect(v.violations[0].kind).toBe('radius');
    expect(v.probe?.url).toBe('http://localhost:5173/');
  });

  it('渲染采集结果写入 probe,静态统计不变', () => {
    const base = parseDesignCheck(SAMPLE);
    const report: ProbeReport = {
      url: 'http://127.0.0.1:3000/',
      title: 'Demo 2',
      viewports: [
        { width: 768, overflow: [], counts: { buttons: 2 }, states: { empty: true }, a11y: [], text_sample: '' },
      ],
      console_errors: [],
      a11y: { available: true, violations: [] },
      notes: ['ok'],
      screenshot: null,
    };
    const v = viewWithProbe(report, base);
    expect(v.total).toBe(2);
    expect(v.probe?.viewports[0].counts.buttons).toBe('2');
    expect(v.probe?.viewports[0].states.empty).toBe('true');
    expect(v.probe?.consoleErrors).toBe(0);
    expect(v.probe?.a11y).toContain('0 项');
  });

  it('从参数 JSON 取采集地址', () => {
    expect(designCheckUrl('{"path":"src","url":"http://localhost:5173/","capture":true}')).toBe(
      'http://localhost:5173/',
    );
    expect(designCheckUrl('{"path":"src"}')).toBeNull();
    expect(designCheckUrl('not json')).toBeNull();
  });
});
