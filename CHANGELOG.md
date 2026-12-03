# 变更日志

本文件记录用户可感知的变化。格式参考 [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)，版本号遵循 [SemVer](https://semver.org/lang/zh-CN/)。分类固定为：新增 / 变更 / 弃用 / 移除 / 修复 / 安全。

## [Unreleased]

## [3.0.0] - 2026-12-03

首个大版本：会话内长出「项目开发工作台」，预览与附件资产统一，行为口径归一，并完成一轮全量质量清理。

### 新增

- **项目开发工作台**：会话右侧检查器由单一「工具流水」扩展为五个页签。
  - 工具流水：工具名、参数摘要、耗时与关联任务，点击跳回来源消息，参数与输出脱敏。
  - 终端：内置 xterm.js 多标签终端，支持 PowerShell / cmd / Git Bash；启动前统一探测可用 shell，探测失败不再伪造 PowerShell，而是禁用新建并提示；WSL 发行版仅在系统装有发行版时才出现入口。
  - 运行：选择工作区应用、启动命令与端口，启停 DevServer（同 id 重启、退出时清理子进程树），运行验证步骤（typecheck / lint / test / build）并汇聚运行时错误。
  - 计划：展示项目画像（包管理器、是否 monorepo、应用数）、缺失脚本提示、文件变更与计划步骤。
  - 性能：对预览反馈、缓存命中、终端回显、面板收放等高频动作做样本统计与预算对比。
- **统一预览（PreviewHost）**：PDF / DOCX / XLSX / PPTX / ZIP / 图片 / 音视频共用一套渲染器与操作栏（外部打开、定位目录、刷新、复制），不再各页各写一套弹窗；ZIP 支持目录预览（500 条 / 100 MB 上限），二进制预览上限 50 MB。
- **附件资产与引用分离**：从附件中心导入到目标会话时，先把文件复制到 `attachments/{target_session}/` 再写入文档块与 FTS 索引，配额按目标会话独立计数，避免会话间运行时串读。
- **分屏工作区**：同一路由内并列多个会话面板，可并排对照上下文与产物。
- **输入草稿暂存**：切换页面或会话后，输入框文字与待发附件芯片自动恢复（图片按需重读，不缓存 data URL）。
- **新增内置工具**：`code_map`、`code_search`（代码结构与符号检索）、`doc_generate`（按模板生成 DOCX）、`image_compose`（多图合成）、`test_run`（跑测试）、`task_output` / `task_stop`（shell / 测试超时转后台后的分页读取与终止）、`skill_load`（按分组加载写工具规格）。

### 变更

- **工具入口归一**：生产代码只允许在 `src/lib/ipc/` 内调用 `invoke`，新增边界测试守护；标题栏、小窗、托盘改为经 `lib/ipc/window.ts` 调用。
- **展示口径归一**：体积文案统一为 `lib/format.ts#formatBytes`；时间格式化统一到 `lib/time.ts`，按后端 SQLite 的 `YYYY-MM-DD HH:MM:SS` 解析，附件中心与知识库不再各写一份。
- **状态订阅收敛**：侧栏、会话页、记忆面板由整店订阅改为细粒度选择器，减少无关重渲染。
- **数据库写入**：WAL 下追加 `synchronous=NORMAL`，降低每次事务的 fsync 开销。
- **附件选择**：移除 `<input accept>` 白名单（由 Windows 文件关联推导，会误挡 `.7z/.doc`），权威拦截交给后端 `attachment_guard`（黑名单 + 可执行魔数）。
- **附件中心预览**：图片灯箱、文本弹窗、媒体弹窗三套实现合并为 `AttachmentPreviewModal`；ZIP 与二进制文件也获得预览入口。
- **终端停止**：DevServer 与终端共用 `terminate_child`，同 id 重启与退出清理行为一致。
- 表格类产物导出、演示文稿导出继续走 MCP 内置工具，命令面与工具面不再各留一份。

### 移除

- **MCP 能力令牌（预授权）整体下线**：删除 `mcp_issue_capability` / `mcp_list_capabilities` / `mcp_revoke_capability` / `mcp_clear_capabilities` 四个命令、`CapabilityStore` / `Scope`、审批链路的令牌消费分支与相关样式。审批仍为「逐次审批 / 工作区 / 完全信任」三档。
- **未接线的预览能力**：删除搜索、缩放、翻页、编辑、diff、回滚等无实现的动作，以及无 UI 入口的 `workspace` 预览来源；旧版 `doc / ppt / xls` 改为明确的元数据降级页。
- **死代码与冗余依赖**：删除 `ExportService`（含 300 行无人调用的测试）、`chatCancel` 事件总线（无任何派发方）、`TutorialCard`、`BudgetRing`、`ResizeHandle`、`lib/export/docStyle.ts`、`src/modules/learning|roleplay` 孤儿样式、41 个无调用方的 IPC 封装、8 个无调用方的后端命令，以及 `pptxgenjs` 依赖。
- 删除无实际语义的格式映射（`7z/rar → zip`、`xls → xlsx`）。

### 修复

- **引用区间号归一化失效**：`citations` 中把短破折号替换成了它自己，导致引用区间号永远不按样式归一；改为把半角连字符统一为短破折号，并补单测。
- **导航失败被吞**：5 处 `nav()` 返回的 Promise 未处理，路由失败时表现为「点了没反应」，已显式 `void` 并纳入类型检查。
- 附件中心时间列可能显示 `Invalid Date`：改用统一的数据库时间解析。
- 同一文件在附件中心与输入框显示不同体积文案（`1.5 KB` vs `1.5K`）。
- 终端探测失败时伪造 PowerShell 入口。

### 安全

- 消除能力令牌残留面：此前「完全信任 → 每次确认」切换后，已签发令牌仍在内存中有效；随能力令牌整体下线一并移除。
- 附件导入改为会话级物理隔离，避免跨会话读取未授权文件。
- 导出前链接继续做协议白名单与转义校验；工具审计日志对 `sk-`、`ghp-`、`Bearer` 等密钥形态脱敏。

### 质量

- 门禁全绿：`tsc` 0 error、`eslint src` 0 error、前端 736 用例、Rust 920 用例、`cargo clippy -D warnings` 0 error、体积预算与文档坏链/版本一致性检查通过。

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
