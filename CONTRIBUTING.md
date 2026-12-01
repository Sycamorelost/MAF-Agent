# 参与贡献

## 先读什么

1. [文档索引](docs/README.md)：按读者任务找材料。
2. [构建与验证](docs/how-to/build-and-verify.md)：本地要跑哪些命令。
3. [架构说明](docs/explanation/architecture.md)：模块边界与请求链路。
4. [UI 设计系统](docs/reference/ui-design-system.md)：改界面前必读。

## 环境

Node.js 18+、pnpm 11（`corepack enable`）、Rust 1.90+、Windows 10/11 + WebView2 + MSVC 工具链。

```powershell
pnpm install
pnpm tauri dev
```

## 提交前必须通过

```powershell
node node_modules/typescript/bin/tsc -b --pretty false
node node_modules/vitest/vitest.mjs run
pnpm run lint
pnpm run format:check
```

Rust 侧改动在 `src-tauri/` 追加：

```powershell
cargo fmt --all -- --check
cargo clippy --lib --all-targets -- -D warnings
cargo test --lib
```

## 变更约定

- **小而聚焦**：一个变更只做一件事，不在功能改动里夹带全文件格式化。经验规模在 200 行上下，超过就拆。
- **行为变化必须有测试**：单测、集成或快照至少一种。
- **不新增超限文件**：单文件 ≤400 行 / 24KB（`src/lib/fileSize.test.ts`）。确需新增时登记基线并写明拆分计划。
- **不新增 lint 错误**：`pnpm run lint` 必须 0 error。
- **界面改动**：附截图或写明可访问性影响（焦点、键盘、对比度、减少动效）。
- **架构决策**：不可逆或影响多模块的选择，补一条 ADR（复制 `docs/adr/template.md`，编号递增）。
- **文档**：按四象限放置，链接用描述性文件名，图片有替代文本；改了用户可见行为同步更新 `CHANGELOG.md`。

## 提交信息

采用约定式前缀，便于自动生成发布说明：

```text
<类型>(<范围>): <简短中文描述>

类型：feat | fix | docs | style | refactor | perf | test | build | ci | chore | revert
范围：chat | mcp | db | provider | settings | docs | ci 等，可省略
```

- `feat` → MINOR，`fix` → PATCH，`BREAKING CHANGE:` 脚注或 `!` → MAJOR。
- 描述用祈使句、不超过 50 字；正文说明「为什么」而不是「改了什么」。
- 一个提交不混入无关格式化。

## 依赖与安全

- 依赖升级单独提交，说明升级原因与影响面。
- 新增高危漏洞会使 CI 失败；存量已评估项必须写入白名单并注明理由与复审日期（见[质量命令清单](docs/reference/quality-commands.md#6-依赖白名单审计策略)）。
- 安全问题不要开公开 issue，按 [SECURITY.md](SECURITY.md) 私下报告。

## 版本发布

`package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json` 三处版本必须一致；打 tag 前确认 `CHANGELOG.md` 有对应条目。
