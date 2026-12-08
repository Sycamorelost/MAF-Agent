//! 样式守卫:把本轮「排版 / 按钮 / 动效」的硬约束固化成测试,
//! 防止后续新增页面再次出现硬编码字号、按钮重复定义、断点倒序等问题。
//! 仅在 node 环境读取 CSS 源码,不依赖 DOM。

import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';

const ROOT = path.resolve(process.cwd(), 'src/styles');

function walk(dir: string): string[] {
  const out: string[] = [];
  for (const name of fs.readdirSync(dir)) {
    const full = path.join(dir, name);
    const stat = fs.statSync(full);
    if (stat.isDirectory()) out.push(...walk(full));
    else if (name.endsWith('.css')) out.push(full);
  }
  return out;
}

const files = walk(ROOT);
const rel = (f: string) => path.relative(ROOT, f).replace(/\\/g, '/');
const read = (f: string) => fs.readFileSync(f, 'utf8');

/** 去掉 @media / @container 内的响应式覆盖块,只保留基础定义。 */
function stripAtBlocks(css: string): string {
  let out = '';
  let i = 0;
  while (i < css.length) {
    const at = css.indexOf('@media', i);
    const at2 = css.indexOf('@container', i);
    const next = [at, at2].filter((n) => n >= 0).sort((a, b) => a - b)[0];
    if (next == null) {
      out += css.slice(i);
      break;
    }
    out += css.slice(i, next);
    const open = css.indexOf('{', next);
    if (open < 0) break;
    let depth = 0;
    let j = open;
    for (; j < css.length; j++) {
      if (css[j] === '{') depth++;
      else if (css[j] === '}') {
        depth--;
        if (depth === 0) {
          j++;
          break;
        }
      }
    }
    i = j;
  }
  return out;
}

/** 取出每条规则的选择器(忽略 @media 等块前缀,只做类名粒度判断)。 */
function selectors(css: string): string[] {
  const out: string[] = [];
  let buf = '';
  for (const ch of css) {
    if (ch === '{') {
      out.push(buf.split('}').pop() ?? '');
      buf = '';
    } else if (ch === '}') {
      buf = '';
    } else {
      buf += ch;
    }
  }
  return out;
}

describe('样式守卫 · 字号', () => {
  it('禁止硬编码 font-size 像素值', () => {
    const bad = files.filter((f) => /font-size\s*:\s*[\d.]+px/.test(read(f))).map(rel);
    expect(bad).toEqual([]);
  });
});

describe('样式守卫 · 按钮', () => {
  it('.btn 只在 _tokens/components.css 定义', () => {
    const bad: string[] = [];
    for (const f of files) {
      if (rel(f) === '_tokens/components.css') continue;
      const hit = selectors(stripAtBlocks(read(f))).some((s) => /^\s*\.btn(?![-_\w])/.test(s));
      if (hit) bad.push(rel(f));
    }
    expect(bad).toEqual([]);
  });

  it('.btn-xs 只允许一处定义', () => {
    const owners = files.filter((f) => selectors(read(f)).some((s) => /(^|[\s,>+~])\.btn-xs(?![-_\w])/.test(s)));
    expect(owners.map(rel)).toEqual(['_tokens/components.css']);
  });
});

describe('样式守卫 · 断点', () => {
  it('420 档必须写在 1100 档之后(否则被覆盖)', () => {
    const css = read(path.join(ROOT, '_tokens/markdown.css'));
    const narrow = css.indexOf('max-width:420');
    const mid = css.indexOf('max-width:1100');
    expect(narrow).toBeGreaterThan(-1);
    expect(mid).toBeGreaterThan(-1);
    expect(narrow).toBeGreaterThan(mid);
  });

  it('420 档补齐全部字号 token', () => {
    const css = read(path.join(ROOT, '_tokens/markdown.css'));
    const start = css.indexOf('max-width:420');
    const block = css.slice(start, css.indexOf('}', css.indexOf('{', start)));
    for (const token of ['--font-body-em', '--font-mini', '--ctl-h', '--titlebar-h']) {
      expect(block).toContain(token);
    }
  });
});

describe('样式守卫 · 输入框留白', () => {
  it('停靠输入框与消息区共用水平间距，宽屏时正文和输入卡仍等宽', () => {
    const css = read(path.join(ROOT, 'chat/composer.css'));
    const rule = css.match(/\.composer\.composer-docked\s*\{([^}]*)\}/)?.[1] ?? '';
    expect(rule).toContain('padding: var(--space-2) var(--pad-x) var(--space-3);');
    expect(rule).toContain('calc(var(--chat-max-w) + var(--pad-x) + var(--pad-x))');
  });
});

describe('样式守卫 · 动效', () => {
  it('禁止 transition 简写(隐式 all 会过渡布局属性)', () => {
    const bad: string[] = [];
    for (const f of files) {
      const css = read(f);
      if (/transition\s*:\s*(all\b|\.?\d)/.test(css)) bad.push(rel(f));
    }
    expect(bad).toEqual([]);
  });

  it('animation 简写不得硬编码时长(统一走 --motion-* token)', () => {
    const bad: string[] = [];
    for (const f of files) {
      const r = rel(f);
      if (r === 'base.css' || r.startsWith('_tokens/')) continue;
      if (/animation\s*:[^;{}]*\b\d+(\.\d+)?m?s\b/.test(read(f))) bad.push(r);
    }
    expect(bad).toEqual([]);
  });
});

describe('样式守卫 · 颜色', () => {
  it('底色 hex 只允许出现在 token 与终端主题内', () => {
    const bad: string[] = [];
    for (const f of files) {
      const r = rel(f);
      if (r.startsWith('_tokens/') || r === 'workbench/terminal.css') continue;
      const css = read(f);
      if (/background\s*:\s*#[0-9a-fA-F]{3,8}/.test(css)) bad.push(r);
    }
    expect(bad).toEqual([]);
  });
});
