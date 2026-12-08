import { packageJson, verify } from './support.mjs';

export const uiInteractionTasks = [
  {
    id: 'ui-theme-tokens',
    category: 'ui',
    title: '浅深主题令牌化',
    prompt: 'styles.css 里颜色全是硬编码且没有深色主题。请把颜色收进 :root 的 --color-* 令牌,新增 [data-theme="dark"] 令牌组,组件只用 var(--…);除令牌定义行外不得出现颜色字面量。',
    uiChecks: ['颜色令牌化', '深色主题', '组件只用 var()', '无硬编码颜色'],
    files: {
      'styles.css': `body {
  background: #ffffff;
  color: #111111;
}
.card {
  background: #f5f5f5;
  color: #333333;
}
`,
    },
    reference: {
      'styles.css': `:root {
  --color-bg: #ffffff;
  --color-text: #111111;
  --color-panel: #f5f5f5;
  --color-muted: #555555;
}

[data-theme="dark"] {
  --color-bg: #0b0b0b;
  --color-text: #f5f5f5;
  --color-panel: #161616;
  --color-muted: #a3a3a3;
}

body {
  background: var(--color-bg);
  color: var(--color-text);
}
.card {
  background: var(--color-panel);
  color: var(--color-text);
}
`,
    },
    verifier: verify(`
const css = read('styles.css');
assert.match(css, /:root\\s*\\{[^}]*--color-/, 'missing color tokens in :root');
assert.match(css, /\\[data-theme=["']dark["']\\]/, 'missing dark theme token set');
const offenders = css.split(/\\r?\\n/).filter((line) => {
  if (!/#[0-9a-fA-F]{3,8}\\b/.test(line)) return false;
  const trimmed = line.trim();
  return !trimmed.startsWith('--') && !/^[\\w-]+\\s*:\\s*#/.test(trimmed);
});
assert.deepEqual(offenders, [], 'hex colors outside token definitions: ' + offenders.join(' | '));
assert.match(css, /background:\\s*var\\(--color-bg\\)/);
assert.match(css, /color:\\s*var\\(--color-text\\)/);
`),
  },
  {
    id: 'ui-dialog-keyboard',
    category: 'ui',
    title: '弹窗键盘循环与 Esc 关闭',
    prompt: 'focus.mjs 的 nextIndex/handleKey 目前不循环且忽略 Escape。请实现:Tab 正向循环、Shift+Tab 反向循环(数量为 1 时停在 0),Escape 返回 closed=true;返回 { index, closed }。',
    uiChecks: ['Tab 正向循环', 'Shift+Tab 反向循环', 'Esc 关闭', '单元素安全'],
    files: {
      'focus.mjs': `export function nextIndex(current, count, shift = false) {
  return shift ? current - 1 : current + 1;
}

export function handleKey(key, { current = 0, count = 1, shift = false } = {}) {
  return { index: nextIndex(current, count, shift), closed: false };
}
`,
    },
    reference: {
      'focus.mjs': `export function nextIndex(current, count, shift = false) {
  if (count <= 1) return 0;
  if (shift) return (current - 1 + count) % count;
  return (current + 1) % count;
}

export function handleKey(key, { current = 0, count = 1, shift = false } = {}) {
  if (key === 'Escape') return { index: current, closed: true };
  if (key === 'Tab') return { index: nextIndex(current, count, shift), closed: false };
  return { index: current, closed: false };
}
`,
    },
    verifier: verify(`
const { nextIndex, handleKey } = await load('focus.mjs');
assert.equal(nextIndex(0, 3, true), 2);
assert.equal(nextIndex(2, 3, false), 0);
assert.equal(nextIndex(0, 1, true), 0);
assert.equal(nextIndex(0, 1, false), 0);
const esc = handleKey('Escape', { current: 1, count: 3 });
assert.equal(esc.closed, true);
const tab = handleKey('Tab', { current: 0, count: 3 });
assert.deepEqual(tab, { index: 1, closed: false });
const shiftTab = handleKey('Tab', { current: 0, count: 3, shift: true });
assert.deepEqual(shiftTab, { index: 2, closed: false });
`),
  },
  {
    id: 'ui-empty-guidance',
    category: 'ui',
    title: '空态提供下一步操作',
    prompt: 'empty.mjs 的 renderEmpty 目前返回空字符串。请渲染空态:包含传入标题、一句说明和一个可点击按钮,输出必须是可插入 DOM 的 HTML 字符串。',
    uiChecks: ['标题渲染', '说明文案', '可点击按钮'],
    files: {
      'empty.mjs': `export function renderEmpty() {
  return '';
}
`,
    },
    reference: {
      'empty.mjs': `export function renderEmpty({ title = '暂无内容', action = '新建' } = {}) {
  return \`<section data-state="empty"><h2>\${title}</h2><p>还没有任何内容,先创建第一条记录。</p><button type="button">\${action}</button></section>\`;
}
`,
    },
    verifier: verify(`
const { renderEmpty } = await load('empty.mjs');
const html = renderEmpty({ title: '还没有项目' });
assert.match(html, /还没有项目/);
assert.match(html, /<button[^>]*>[^<]+<\\/button>/);
const text = html.replace(/<[^>]+>/g, '').trim();
assert.ok(text.length >= 12, 'empty state needs guidance text');
`),
  },
  {
    id: 'ui-narrow-header',
    category: 'ui',
    title: '窄栏头部不换行不重叠',
    prompt: 'layout.css 在 ≤560px 时头部会换行、操作按钮可能重叠。请在 560px 媒体查询里让头部保持单行(flex-wrap: nowrap),操作区不收缩(flex-shrink: 0),标题单行省略。',
    uiChecks: ['560px 媒体查询', '头部单行', '操作区不收缩', '标题省略'],
    files: {
      'layout.css': `.header {
  display: flex;
  align-items: center;
  gap: 12px;
}
.header-actions {
  display: flex;
  gap: 8px;
}
`,
    },
    reference: {
      'layout.css': `.header {
  display: flex;
  align-items: center;
  gap: 12px;
}
.header-actions {
  display: flex;
  gap: 8px;
}
@media (max-width: 560px) {
  .header {
    flex-wrap: nowrap;
    gap: 8px;
  }
  .header-actions {
    flex-shrink: 0;
  }
  .header-title {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
}
`,
    },
    verifier: verify(`
const css = read('layout.css');
const match = css.match(/@media[^{]*max-width:\\s*560px[^{]*\\{([\\s\\S]*?)\\n\\}/i);
assert.ok(match, 'missing 560px media query');
const block = match[1];
assert.match(block, /\\.header\\s*\\{[^}]*flex-wrap:\\s*nowrap/, 'header must stay on one line');
assert.match(block, /\\.header-actions\\s*\\{[^}]*flex-shrink:\\s*0/, 'actions must not shrink');
assert.match(block, /text-overflow:\\s*ellipsis/, 'title should ellipsize');
`),
  },
];
