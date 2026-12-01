# 操作指南：新增一个界面控件

> 归属：操作指南 | 负责人：@Sycamorelost | 复审日期：2027-05-31

以「在消息工具栏加一个复制按钮」为例，走一遍本项目的前端约定。令牌含义见[UI 设计系统](../reference/ui-design-system.md)。

## 1. 组件文件

- 位置：按域放在 `src/components/`（通用）或 `src/pages/<域>/`（页面内专用）。
- 形态：`export default function Xxx(...)`，顶部一句中文 JSDoc 说明职责，不写废话注释。
- 单文件上限 400 行 / 24KB（`src/lib/fileSize.test.ts` 会拦截）；超了先拆子组件。

```tsx
/** 消息工具栏的复制按钮：复制正文并给出 1.5s 的完成反馈。 */
export default function CopyButton({ text }: { text: string }) {
  const [done, setDone] = useState(false);

  async function copy() {
    await navigator.clipboard.writeText(text);
    setDone(true);
    setTimeout(() => setDone(false), 1500);
  }

  return (
    <button type="button" className="msg-act" onClick={() => void copy()} aria-label={done ? '已复制' : '复制消息'}>
      <svg aria-hidden="true" viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor">
        <rect x="5.5" y="5.5" width="8" height="8" rx="1.5" />
        <path d="M10.5 5.5v-2a1 1 0 0 0-1-1h-6a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2" />
      </svg>
    </button>
  );
}
```

要点：

- `type="button"` 显式声明，避免在表单里误触发提交。
- 异步事件处理器用 `onClick={() => void copy()}`，满足 `no-floating-promises` 且不产生未处理拒绝。
- 图标 `aria-hidden="true"`，按钮本身用 `aria-label` 承载语义；`title` 只作补充。
- 图标只用线性 SVG，颜色继承 `currentColor`，不写 emoji。

## 2. 样式

- 写在该域的 CSS 里（如 `src/styles/chat.css`），类名前缀跟随域（`msg-`、`ta-`、`tb-`）。
- 颜色、间距、圆角、字号、层级全部用令牌；禁止十六进制色值与裸像素。

```css
.msg-act {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  height: var(--ctl-h);
  padding: 0 var(--ctl-pad);
  border: 1px solid var(--border);
  border-radius: var(--radius-s);
  background: var(--bg-surface);
  color: var(--text-2);
  cursor: pointer;
}
.msg-act:hover { background: var(--bg-hover); color: var(--text-1); }
.msg-act:active { background: var(--bg-active); }
.msg-act:disabled { color: var(--text-4); cursor: default; }
/* 焦点环由全局 :focus-visible 提供，不在组件里覆盖 outline */
```

## 3. 挂载与状态

- 组件本身不直接调 `invoke`：IPC 走 `src/lib/ipc/*`，状态走 `src/stores/*`（Zustand）。
- 每个 store 至少一条测试；涉及分支逻辑的组件配 `*.test.tsx`。
- 需要跨组件共享的临时状态放入对应 store，不要在组件间透传回调链。

## 4. 自检

```powershell
node node_modules/typescript/bin/tsc -b --pretty false
node node_modules/vitest/vitest.mjs run
pnpm run lint
```

再人工确认：

| 项 | 期望 |
|---|---|
| Tab 聚焦 | 焦点环可见，不被容器裁切 |
| 键盘操作 | Enter / Space 可触发；浮层 `Esc` 可关 |
| 明暗主题 | 两套都检查，`--text-3` 不承载正文 |
| 减少动效 | 系统开启后无过渡动画 |
| 对比度 | 正文 4.5:1、图标与边框 3:1 |
| 目标尺寸 | ≥24×24 CSS 像素 |
| 图标按钮 | 有 `aria-label`，无 emoji |
