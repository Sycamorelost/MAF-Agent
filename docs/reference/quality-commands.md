# 参考：质量命令清单

> 归属：参考 | 负责人：@Sycamorelost | 复审日期：2027-05-31

一条命令对应一项可判定的检查。命令在本仓库根目录执行，Rust 命令在 `src-tauri/` 执行。

## 1. 四条常设门

| 检查 | 命令 | 期望 |
|---|---|---|
| 类型 | `node node_modules/typescript/bin/tsc -b --pretty false` | 0 error |
| 单测 | `node node_modules/vitest/vitest.mjs run` | 全绿 |
| 前端静态检查 | `pnpm run lint` | 0 error |
| 格式 | `pnpm run format:check` | 无差异 |

## 2. Rust

| 检查 | 命令 | 期望 |
|---|---|---|
| 格式 | `cargo fmt --all -- --check` | 无输出 |
| 静态检查 | `cargo clippy --lib --all-targets -- -D warnings` | 无告警 |
| 测试 | `cargo test --lib` | 全绿 |
| 依赖漏洞 | `cargo audit` | 0 条未评估告警（忽略项见 `src-tauri/.cargo/audit.toml`） |
| 依赖策略 | `cargo deny check advisories licenses bans sources` | 无 deny 级问题（策略见 `src-tauri/deny.toml`） |
| 变异测试 | `cargo mutants --file src/websearch/filter.rs --timeout 60` | 得分不低于记录基线 |

> Windows 中文控制台下 `cargo-mutants` 读取测试日志时可能报 `stream did not contain valid UTF-8`（`link.exe` 等工具按 GBK 输出）。先在当前会话执行 `chcp 65001` 并设置 `[Console]::OutputEncoding = [System.Text.Encoding]::UTF8` 再运行；仍失败则把该任务交给 CI 的 Linux 作业。

## 3. 前端专项

| 检查 | 命令 | 期望 |
|---|---|---|
| 覆盖率 | `pnpm run test:coverage` | 不低于 `vitest.config.ts` 中的阈值 |
| 文件体积 | `node node_modules/vitest/vitest.mjs run src/lib/fileSize.test.ts` | 通过 |
| 依赖漏洞 | `pnpm audit --audit-level=high` | 0 高危 |
| 版本一致 | `node scripts/check-version.mjs` | `package.json` / `Cargo.toml` / `tauri.conf.json` 同版本 |
| 前端体积预算 | `node scripts/check-bundle-size.mjs` | 首屏 JS 不超预算 |

## 4. 文档

| 检查 | 命令 | 期望 |
|---|---|---|
| 格式 | `pnpm run docs:lint` | 通过 |
| 坏链 | `pnpm run docs:links` | 0 坏链、0 悬空引用 |

## 5. 汇总

| 命令 | 输出 |
|---|---|
| `powershell -File scripts/quality.ps1` | 上述检查的逐项结果与关键指标，可存档对比 |
| `node scripts/release-notes.mjs` | 自上一个 tag 起、按提交类型分组的发布说明 |
| `node scripts/list-components.mjs` | 重新生成[组件清单](components.md) |
| `powershell -File scripts/dora.ps1 -Days 90` | 发布频率与变更前置时间的近似值 |

## 5.1 暂未启用的检查（环境受限，需人工/CI 补位）

| 检查 | 现状 | 启用步骤 |
|---|---|---|
| 浏览器级 axe 扫描与视觉回归 | 本机下载 Chromium 被 TLS 中间证书拦截（`UNABLE_TO_VERIFY_LEAF_SIGNATURE`），无法本地生成基线 | 在可访问 Playwright CDN 的机器或 CI 上执行 `pnpm add -D @playwright/test @axe-core/playwright`、`playwright install chromium`，先只跑 axe（`serious/critical` 必须为 0），再对关键界面加 `toHaveScreenshot()` 基线 |
| 读屏抽查 | 需人工 | 每季度一次 NVDA + 纯键盘走查对话、设置、审批弹窗（见 [ADR 0002](../adr/0002-defer-uia-bridge.md)） |
| `pnpm audit`（本地） | 本地 npm 镜像不实现审计端点（`ERR_PNPM_AUDIT_ENDPOINT_NOT_EXISTS`），直连 npmjs 又被 TLS 拦截 | 在 CI（默认 registry）执行；本地如需自查可换用官方 registry 或稍后用 `pnpm audit --registry=...` |
| `cargo deny check` | 配置已就绪（`src-tauri/deny.toml`），本地未安装该子命令 | `cargo install cargo-deny --locked` 后执行，或交给 CI |

## 6. 依赖白名单（审计策略）

`pnpm audit` 与 `cargo audit` 均为**阻断式**：

- 新增高危（high / critical）漏洞直接使 CI 变红，必须修复或升级依赖。
- 存量已评估项写入明确白名单并注明理由与到期复审日期：
  - 前端：`package.json` 的 `pnpm.auditConfig.ignoreCves` 或 `auditConfig.ignoreGhsas`（键为公告编号，附注释说明）。
  - Rust：`src-tauri/.cargo/audit.toml` 的 `[advisories].ignore`，每条写明影响面与缓解措施。
- 白名单条目必须有复审日期；到期未复审视为缺陷。
