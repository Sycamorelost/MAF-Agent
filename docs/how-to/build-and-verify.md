# 操作指南：构建与验证

> 归属：操作指南 | 负责人：@Sycamorelost | 复审日期：2027-05-31

改动之后按本文跑一遍命令。**原则：能在本地复现的，不要留给 CI 发现。**

## 0. 环境

- Node.js 18+、pnpm 11（`corepack enable`）、Rust 1.90+、Windows 10/11 + WebView2 + MSVC 工具链。
- PowerShell 5 不支持 `&&`：命令逐行执行，或写成 `cmd; if ($LASTEXITCODE -eq 0) { ... }`。
- 所有前端命令都可以直接用 `node node_modules/...` 调用，避免 PATH 依赖。

## 1. 改前端（TS/TSX/CSS）

```powershell
node node_modules/typescript/bin/tsc -b --pretty false   # 类型检查
node node_modules/vitest/vitest.mjs run                  # 单元测试
pnpm run lint                                            # ESLint(类型感知 + hooks + a11y)
pnpm run format:check                                    # Prettier 格式
```

按需：

| 目的 | 命令 |
|---|---|
| 只看某个测试文件 | `node node_modules/vitest/vitest.mjs run src/lib/systemPrompt.test.ts` |
| 自动修可修的 lint 问题 | `pnpm run lint:fix` |
| 自动格式化 | `pnpm run format` |
| 覆盖率与阈值校验 | `pnpm run test:coverage` |
| 体积守卫 | `node node_modules/vitest/vitest.mjs run src/lib/fileSize.test.ts` |

## 2. 改后端（Rust）

在 `src-tauri/` 下执行：

```powershell
cargo fmt --all -- --check
cargo clippy --lib --all-targets -- -D warnings
cargo test --lib
```

跨平台改动（`#[cfg(...)]`）额外确认非 Windows 目标可编译：CI 的 `rust-linux-check` 作业执行 `cargo check --lib`。

## 3. 改界面（组件/CSS）

除 §1 外，额外确认：

1. 令牌走查：新增颜色/圆角/间距/层级是否全部来自令牌（规范见[UI 设计系统](../reference/ui-design-system.md)）。
2. 状态齐全：hover / focus-visible / active / disabled。
3. 键盘可达：Tab 能到，焦点环可见，`Esc` 能关闭浮层。
4. 减少动效：打开系统「减少动态效果」后无动画。
5. 明暗主题各看一遍；图标按钮有 `aria-label`。

## 4. 完整发布前验证

```powershell
node node_modules/typescript/bin/tsc -b --pretty false
node node_modules/vitest/vitest.mjs run
pnpm run lint
pnpm run test:coverage
node node_modules/@tauri-apps/cli/tauri.js build
```

产物在 `src-tauri/target/release/bundle/`（NSIS / MSI）。体积相对上版增幅超过 5% 需要说明原因。

## 5. 改文档

```powershell
pnpm run docs:lint     # markdownlint
pnpm run docs:links    # 坏链检查(README + docs)
```

文档要求：四象限归属正确、链接有效、无悬空引用（指向不存在的文件）。

## 6. 一次性质量巡检

```powershell
powershell -File scripts/quality.ps1
```

输出项：类型检查、单测、lint、覆盖率、Rust 测试、文件体积、文档坏链、包体。适合发版前存档对比。

## 7. 提交前检查表

| 检查 | 是否必须 |
|---|---|
| 行为变化有测试 | 必须 |
| `tsc -b` 0 error | 必须 |
| `vitest run` 全绿 | 必须 |
| `pnpm run lint` 0 error | 必须 |
| Rust 侧改动：`fmt` / `clippy` / `test` 全过 | 必须 |
| 未新增超限文件 | 必须 |
| 提交信息符合约定式前缀 | 必须 |
| 架构决策有 ADR；版本变化更新 CHANGELOG | 视情况 |
