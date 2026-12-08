import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const tokens = readFileSync(resolve('src/styles/settings/tokens.css'), 'utf8');
const drawer = readFileSync(resolve('src/styles/settings/todos.css'), 'utf8');
const compact = tokens.slice(
  tokens.indexOf('/* ---------- harness 任务清单条'),
  tokens.indexOf('/* ---------- 工作台模式'),
);
const css = `${compact}\n${drawer}`;

describe('ChatTodos 主题与动效约束', () => {
  it('紧凑栏和抽屉只使用语义颜色与 Composer 阴影', () => {
    expect(css).not.toMatch(/#[0-9a-fA-F]{3,8}\b/);
    expect(css).not.toMatch(/rgba\s*\(/);
    expect(compact).toContain('background: var(--bg-surface);');
    expect(compact).toContain('box-shadow: var(--shadow-composer);');
    expect(compact).toContain('background: var(--bg-hover);');
    expect(drawer).toContain('background: var(--bg-surface);');
    expect(drawer).toContain('box-shadow: var(--shadow-composer);');
  });

  it('复用抽屉动效，不保留自造关键帧或文本圆点状态', () => {
    expect(drawer).toContain('var(--drawer-dur)');
    expect(drawer).toContain('var(--drawer-ease)');
    expect(drawer).not.toContain('@keyframes');
    expect(css).not.toContain('.todo-dot');
    expect(css).toContain('prefers-reduced-motion');
  });
});
