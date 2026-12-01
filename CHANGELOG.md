# 变更日志

本文件记录用户可感知的变化。格式参考 [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)，版本号遵循 [SemVer](https://semver.org/lang/zh-CN/)。分类固定为：新增 / 变更 / 弃用 / 移除 / 修复 / 安全。

## [Unreleased]

## [2.12.0] - 2026-12-01

### 新增

- 文档体系：`docs/` 按教程、操作指南、参考、解释四象限组织，新增架构说明、UI 设计系统规范、组件清单、架构决策记录（ADR）与文档索引。
- 前端静态检查：ESLint（类型感知 + react-hooks + jsx-a11y）与 Prettier 格式检查（只校验本次改动文件，避免存量巨型 diff）。
- 覆盖率：`@vitest/coverage-v8`，阈值按实测基线锁定，只升不降。
- 依赖策略：`cargo-deny` 配置（许可证 / 来源 / 禁用 / 重复依赖），补充 `cargo audit`。
- 文档检查：markdownlint 与坏链、悬空引用检查进入 CI。
- 可访问性基线：全局键盘焦点环、系统「减少动态效果」适配。
- 报告质量契约：系统提示「文档生成」段新增结论先行、主张可追溯、口径一致、图表规范、引用格式、成稿自检六条。
- 测试强度：`websearch/filter.rs` 与 `websearch/budget.rs` 增加 proptest 属性测试（URL 规范化幂等、条数与同域上限、黑名单不回流、确定性、预算单调耗尽）；前端使用 fast-check 检查检索式规划、URL 规范化与证据合并不变量；新增 `cargo-mutants` 配置用于核心模块变异测试。
- 发布与合规：README 更新摘要、关于页动态版本、核心开源组件致谢与 NOTICE 许可证分组声明。
- 工程脚本：`scripts/quality.ps1` 一键巡检、`scripts/check-version.mjs` 三处版本一致、`scripts/check-bundle-size.mjs` 前端体积预算、`scripts/check-links.mjs` 文档坏链、`scripts/release-notes.mjs` 发布说明、`scripts/list-components.mjs` 组件清单、`scripts/dora.ps1` DORA 指标近似采集。

### 变更

- `pnpm audit` 由「只报告」改为「阻断」：新增高危依赖漏洞会使 CI 失败。
- `src/styles/_tokens/variables.css` 中指向不存在的 `05-ui-design-system.md` 的引用，改为指向 `docs/reference/ui-design-system.md`。

### 修复

- 修正 README 中版本号与 `package.json` 不一致的问题。
- 修复 URL 在空查询分隔符前含空白时重复规范化结果不一致的问题，并加入 fast-check 收缩反例的固定回归。

### 安全

- Vitest 与 `@vitest/coverage-v8` 升至 3.2.6；在现有兼容范围内将 Tinypool、glob、image-size 分别锁定到 2.1.2、10.5.0、2.0.3，消除审计中的 3 个 critical 与 3 个 high 漏洞。
- Rust 依赖升级 rusqlite 0.43、rmcp 3.12、cookie 0.18.3、url 2.5.9；DOCX 在进入旧版 docx-rs 前增加 zip 9 安全闸，拒绝加密与非常用压缩格式。上游尚无修复版的传递依赖按具体调用路径登记精确豁免。

## [2.11.1] - 2026-11-26

首个纳入变更日志的版本。此前的版本历史请查阅 git 提交记录与 release 标签。

### 修复

- 输出持久化：切换页面后会话不再中断。
