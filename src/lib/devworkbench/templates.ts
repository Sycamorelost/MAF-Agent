//! 脚手架设计模板:3 套主题令牌 + 四态组件骨架。
//!
//! 生成项目即带令牌与四态示例,避免「先写硬编码再回头补设计」。
//! 颜色字面量只允许出现在令牌定义里;组件一律使用 `var(--…)`。

export const TOKENS_CSS = `/* 设计令牌(唯一允许写颜色字面量的地方);组件只用 var(--…) */
:root {
  --color-bg: #f8fafc;
  --color-panel: #ffffff;
  --color-text: #0f172a;
  --color-muted: #64748b;
  --color-brand: #2563eb;
  --color-on-brand: #ffffff;
  --color-danger: #dc2626;
  --color-ok: #15803d;
  --space-1: 4px;
  --space-2: 8px;
  --space-3: 16px;
  --space-4: 24px;
  --radius-1: 6px;
  --radius-2: 12px;
  --text-sm: 13px;
  --text-base: 15px;
  --text-lg: 20px;
}

[data-theme='warm'] {
  --color-bg: #fffaf3;
  --color-panel: #fff3e3;
  --color-text: #3b2a1a;
  --color-muted: #8a6a4a;
  --color-brand: #c2410c;
}

[data-theme='contrast'] {
  --color-bg: #000000;
  --color-panel: #111111;
  --color-text: #ffffff;
  --color-muted: #d4d4d4;
  --color-brand: #60a5fa;
  --color-on-brand: #0b1220;
  --color-danger: #f87171;
  --color-ok: #4ade80;
}

* { box-sizing: border-box; }
body {
  margin: 0;
  background: var(--color-bg);
  color: var(--color-text);
  font: var(--text-base) / 1.6 system-ui, sans-serif;
}
.app { max-width: 960px; margin: 0 auto; padding: var(--space-4) var(--space-3); }
.card {
  background: var(--color-panel);
  border-radius: var(--radius-2);
  padding: var(--space-3);
  margin-block: var(--space-3);
}
.row { display: flex; flex-wrap: wrap; gap: var(--space-2); }
.muted { color: var(--color-muted); font-size: var(--text-sm); }
button {
  font: inherit;
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-1);
  border: 1px solid var(--color-muted);
  background: var(--color-panel);
  color: var(--color-text);
}
button[data-primary='true'] { background: var(--color-brand); border-color: var(--color-brand); color: var(--color-on-brand); }
button:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 2px; }
@media (max-width: 560px) {
  .row { flex-direction: column; }
  .app { padding: var(--space-3) var(--space-2); }
}
`;

export const REACT_APP = `import { useState } from 'react';
import { StateView, type ViewState } from './components/StateView';

export default function App() {
  const [state, setState] = useState<ViewState>('loading');

  return (
    <main className="app">
      <header className="row">
        <h1 style={{ fontSize: 'var(--text-lg)', margin: 0 }}>Hello</h1>
        <span className="muted">四态示例 · 令牌驱动</span>
      </header>

      <section className="card">
        <div className="row" role="group" aria-label="切换视图状态">
          {(['loading', 'empty', 'error', 'success'] as ViewState[]).map((key) => (
            <button
              key={key}
              type="button"
              data-primary={state === key ? 'true' : undefined}
              aria-pressed={state === key}
              onClick={() => setState(key)}
            >
              {key}
            </button>
          ))}
        </div>
      </section>

      <section className="card" aria-live="polite">
        <StateView state={state} onRetry={() => setState('success')}>
          <p>成功态:这里放真实内容。</p>
        </StateView>
      </section>
    </main>
  );
}
`;

export const STATE_VIEW = `import type { ReactNode } from 'react';

export type ViewState = 'loading' | 'empty' | 'error' | 'success';

export function StateView({
  state,
  onRetry,
  children,
}: {
  state: ViewState;
  onRetry?: () => void;
  children?: ReactNode;
}) {
  if (state === 'loading') return <p className="muted">加载中…</p>;
  if (state === 'empty') {
    return (
      <div>
        <p>暂无数据</p>
        <button type="button" data-primary="true">新建第一条</button>
      </div>
    );
  }
  if (state === 'error') {
    return (
      <div role="alert">
        <p>加载失败,请重试。</p>
        {onRetry ? <button type="button" onClick={onRetry}>重试</button> : null}
      </div>
    );
  }
  return <>{children}</>;
}
`;
