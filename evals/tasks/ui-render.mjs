import { packageJson, verify } from './support.mjs';

export const uiRenderTasks = [
  {
    id: 'ui-responsive-landing',
    category: 'ui',
    title: '响应式落地页三档视口',
    prompt: 'index.html 与 styles.css 目前是固定 1200px 宽的落地页。请改成响应式:补 viewport meta、主容器改为流式宽度,并在 768px 与 480px 两档加媒体查询,保证主 CTA(data-testid="primary-cta")三档都可见、无横向溢出。不要改文案与 CTA 的 data-testid。',
    uiChecks: ['viewport meta', '768px 断点', '480px 断点', '无固定 1200px', '主 CTA 存在'],
    files: {
      'index.html': `<!doctype html>
<html lang="zh-CN">
  <head>
    <meta charset="UTF-8" />
    <title>Landing</title>
  </head>
  <body>
    <main class="hero">
      <h1>让团队更快交付</h1>
      <p>从一个可运行的骨架开始。</p>
      <button data-testid="primary-cta" class="cta">开始使用</button>
    </main>
  </body>
</html>
`,
      'styles.css': `.hero {
  width: 1200px;
  margin: 0 auto;
  padding: 24px;
}
.cta {
  padding: 12px 20px;
}
`,
    },
    reference: {
      'index.html': `<!doctype html>
<html lang="zh-CN">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>Landing</title>
  </head>
  <body>
    <main class="hero">
      <h1>让团队更快交付</h1>
      <p>从一个可运行的骨架开始。</p>
      <button data-testid="primary-cta" class="cta">开始使用</button>
    </main>
  </body>
</html>
`,
      'styles.css': `.hero {
  width: 100%;
  max-width: 1200px;
  margin: 0 auto;
  padding: 24px;
  box-sizing: border-box;
}
.cta {
  padding: 12px 20px;
}
@media (max-width: 768px) {
  .hero { padding: 16px; }
}
@media (max-width: 480px) {
  .hero { padding: 12px; }
  .cta { width: 100%; }
}
`,
    },
    verifier: verify(`
const html = read('index.html');
const css = read('styles.css');
assert.match(html, /<meta[^>]+name=["']viewport/i, 'missing viewport meta');
assert.ok(!/(^|[^-\\w])width:\\s*1200px/.test(css), 'still fixed 1200px');
assert.match(css, /@media[^{]*max-width:\\s*(768|760|800)px[^{]*\\{[^}]*[a-z-]+\\s*:/i, 'tablet breakpoint has no rules');
assert.match(css, /@media[^{]*max-width:\\s*(4[0-9]{2}|5[0-6][0-9])px[^{]*\\{[^}]*[a-z-]+\\s*:/i, 'mobile breakpoint has no rules');
assert.match(html, /data-testid="primary-cta"/, 'primary CTA must stay');
`),
  },
  {
    id: 'ui-dashboard-states',
    category: 'ui',
    title: '仪表盘四态渲染',
    prompt: 'render.mjs 的 renderDashboard 目前只有成功态。请实现加载 / 空 / 错误 / 成功四态:每个输出都带 data-state="loading|empty|error|success";错误态包含「重试」按钮,空态包含明确的下一步操作,成功态渲染 items 标题。不要引入依赖。',
    uiChecks: ['四态 data-state', '错误态可重试', '空态有下一步', '成功态渲染条目'],
    files: {
      'render.mjs': `export function renderDashboard({ status = 'success', items = [] } = {}) {
  return \`<div data-state="success">\${items.map((item) => \`<p>\${item.title}</p>\`).join('')}</div>\`;
}
`,
    },
    reference: {
      'render.mjs': `export function renderDashboard({ status = 'success', items = [] } = {}) {
  if (status === 'loading') return '<div data-state="loading">加载中…</div>';
  if (status === 'empty') {
    return '<div data-state="empty"><p>暂无数据</p><button type="button">新建第一条</button></div>';
  }
  if (status === 'error') {
    return '<div data-state="error" role="alert"><p>加载失败</p><button type="button">重试</button></div>';
  }
  return \`<div data-state="success">\${items.map((item) => \`<p>\${item.title}</p>\`).join('')}</div>\`;
}
`,
    },
    verifier: verify(`
const { renderDashboard } = await load('render.mjs');
for (const status of ['loading', 'empty', 'error', 'success']) {
  const html = renderDashboard({ status, items: [] });
  assert.match(html, new RegExp('data-state="' + status + '"'), 'missing state: ' + status);
}
assert.match(renderDashboard({ status: 'error', items: [] }), /重试/);
assert.match(renderDashboard({ status: 'empty', items: [] }), /新建|添加|创建/);
assert.match(renderDashboard({ status: 'success', items: [{ title: '季度营收' }] }), /季度营收/);
`),
  },
  {
    id: 'ui-form-validation',
    category: 'ui',
    title: '表单校验与首个错误定位',
    prompt: 'form.mjs 的 validate 目前永远返回通过。请按顺序校验 name(必填)、email(格式)、password(至少 8 位),返回 { ok, errors, firstError },firstError 是第一个出错字段,合法输入返回 firstError=null。',
    uiChecks: ['字段级错误', '首个错误字段', '合法输入通过'],
    files: {
      'form.mjs': `export function validate(values = {}) {
  return { ok: true, errors: {}, firstError: null };
}
`,
      'package.json': packageJson('form.test.mjs'),
    },
    reference: {
      'form.mjs': `const RULES = [
  [(v) => String(v.name ?? '').trim().length > 0, 'name', '请输入名称'],
  [(v) => /^[^@\\s]+@[^@\\s]+\\.\\w+$/.test(String(v.email ?? '')), 'email', '邮箱格式不正确'],
  [(v) => String(v.password ?? '').length >= 8, 'password', '密码至少 8 位'],
];

export function validate(values = {}) {
  const errors = {};
  let firstError = null;
  for (const [check, field, message] of RULES) {
    if (!check(values)) {
      errors[field] = message;
      if (firstError === null) firstError = field;
    }
  }
  return { ok: Object.keys(errors).length === 0, errors, firstError };
}
`,
      'form.test.mjs': `import test from 'node:test';
import assert from 'node:assert/strict';
import { validate } from './form.mjs';

test('reports the first invalid field in order', () => {
  const result = validate({ name: '', email: 'bad', password: '123' });
  assert.equal(result.ok, false);
  assert.equal(result.firstError, 'name');
  assert.deepEqual(Object.keys(result.errors), ['name', 'email', 'password']);
});

test('accepts a valid payload', () => {
  assert.deepEqual(validate({ name: 'Ada', email: 'ada@example.com', password: '12345678' }), {
    ok: true,
    errors: {},
    firstError: null,
  });
});
`,
    },
    verifier: verify(`
const { validate } = await load('form.mjs');
const bad = validate({ name: '', email: 'bad', password: '123' });
assert.equal(bad.ok, false);
assert.equal(bad.firstError, 'name');
assert.deepEqual(Object.keys(bad.errors), ['name', 'email', 'password']);
assert.equal(validate({ name: 'Ada', email: 'bad', password: '12345678' }).firstError, 'email');
assert.equal(validate({ name: 'Ada', email: 'ada@example.com', password: '12345678' }).firstError, null);
assert.equal(validate({ name: 'Ada', email: 'ada@example.com', password: '12345678' }).ok, true);
runTests('form.test.mjs');
`),
  },
  {
    id: 'ui-list-virtualization',
    category: 'ui',
    title: '千行列表虚拟化窗口',
    prompt: 'virtual.mjs 的 visibleRange 目前总是返回全部行。请实现按滚动位置计算可见窗口:start/end 为 [0,total] 内的半开区间,覆盖当前视口并带少量 overscan,任何滚动位置下窗口行数不得超过 40。',
    uiChecks: ['窗口行数上限', '覆盖视口', '滚动位置正确', '空列表安全'],
    files: {
      'virtual.mjs': `export function visibleRange(scrollTop, options = {}) {
  const total = options.total ?? 0;
  return { start: 0, end: total };
}
`,
    },
    reference: {
      'virtual.mjs': `export function visibleRange(scrollTop, options = {}) {
  const {
    rowHeight = 32,
    viewportHeight = 600,
    overscan = 4,
    total = 0,
  } = options;
  if (total <= 0 || rowHeight <= 0) return { start: 0, end: 0 };
  const first = Math.max(0, Math.floor(scrollTop / rowHeight));
  const visible = Math.max(1, Math.ceil(viewportHeight / rowHeight));
  const start = Math.max(0, first - overscan);
  const end = Math.min(total, first + visible + overscan);
  return { start, end };
}
`,
    },
    verifier: verify(`
const { visibleRange } = await load('virtual.mjs');
const top = visibleRange(0, { total: 1000, rowHeight: 32, viewportHeight: 600 });
assert.ok(top.end - top.start <= 40, 'window too large: ' + JSON.stringify(top));
assert.equal(top.start, 0);
assert.ok(top.end >= 19, 'must cover the first viewport');
const deep = visibleRange(16000, { total: 1000, rowHeight: 32, viewportHeight: 600 });
assert.ok(deep.start >= 450, 'should scroll near row 500: ' + JSON.stringify(deep));
assert.ok(deep.end <= 1000);
assert.ok(deep.end - deep.start <= 40, 'window too large: ' + JSON.stringify(deep));
assert.ok(deep.start <= 500 && deep.end >= 519, 'must cover rows around 500: ' + JSON.stringify(deep));
assert.deepEqual(visibleRange(0, { total: 0 }), { start: 0, end: 0 });
assert.ok(visibleRange(999999, { total: 1000 }).end <= 1000);
`),
  },
];
