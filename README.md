# myAgent

> 本地优先的 Windows 桌面智能体工作台。模型能力由你自备的 API 提供，会话、记忆与文件都留在本机。

myAgent 是一个基于 **Tauri 2 + Rust + React 19** 的桌面应用。它不做模型托管，也不做数据中转：你填入自己的 OpenAI 兼容端点与 API Key，应用只与该端点直连；其余数据（会话、分支、记忆、笔记、附件、产物、用量）写入本地 SQLite 与纯文本文件。

**当前版本**：v3.3.0
**许可证**：Apache-2.0（第三方衍生声明见 [NOTICE](NOTICE)）
**平台**：Windows 10 / 11（64 位）

---

## 目录

- [概述](#概述)
- [v3.3.0 更新摘要](#v330-更新摘要)
- [功能](#功能)
- [技术架构](#技术架构)
- [隐私与安全](#隐私与安全)
- [系统要求](#系统要求)
- [开发与构建](#开发与构建)
- [配置模型服务商](#配置模型服务商)
- [项目结构](#项目结构)
- [数据存储](#数据存储)
- [快捷键](#快捷键)
- [已知限制](#已知限制)
- [第三方致谢](#第三方致谢)
- [许可证](#许可证)
- [完整文档索引](docs/README.md)

---

## 概述

| 维度     | 说明                                                                                                                    |
| -------- | ----------------------------------------------------------------------------------------------------------------------- |
| 形态     | 无边框主窗口 + 托盘常驻；双击托盘图标弹出贴任务栏的窄版小窗；主窗口可并列多个会话面板（分屏工作区）                     |
| 前端     | React 19 + TypeScript 5.8 + Vite 6 + Zustand 5 + React Router 7                                                         |
| 后端     | Rust（edition 2024，rust-version 1.90），约 250 个 `#[tauri::command]` IPC 入口                                            |
| 数据库   | SQLite（rusqlite bundled），迁移版本 `SCHEMA_VERSION = 64`                                                              |
| 模型接入 | OpenAI 兼容协议，内置 OpenAI / DeepSeek / Kimi / 通义千问 / 智谱 GLM 模板，可自定义端点                                 |
| 工具     | 内置约 70 个（含 `novel_project` / `paper_search` / `math_run` / `math_check`）+ 外部 MCP Server                                                          |
| 子代理   | `delegate` / `spawn_agents` 内置；Explorer / Worker / Reviewer 三角色，整树不限 token，读写并发闸门，可选 worktree 隔离 |
| 渲染     | react-markdown + KaTeX + Mermaid + ECharts + highlight.js + xterm.js                                                    |

安装包约 22 MB（NSIS）/ 30 MB（MSI），前端构建产物约 11 MB（gzip 后约 2.6 MB）。体积主要来自复用系统 WebView2，而不是捆绑 Chromium。

---

## v3.3.0 更新摘要

Chat / Task 双流程分流 + token 开销优化。

- **Chat / Task 双流程分流**：chat 用精简物理契约（不含 shell/工程交付），task 用全量契约 + 工程门控。
- **Chat 工具 schema 裁剪**：白名单从 19 个减至 2 个（`present` + `get_now`），省 ~5-8K token。
- **Chat 思考降级**：medium → low，闲聊不烧思考 token。
- **闲聊跳过记忆注入**：短消息（<100 字）跳过 `memoryCompose`。
- **小窗锁 Chat**：小窗只支持对话模式。
- **启动动画渐变缩放**：scale+opacity 400ms 缓动。
- **Task 工程门控**：Write Gate / Test Gate / Deliver Gate。
- **结构化错误信封**：错误映射为 {code, category, remediation}。
- **计划 digest 校验**：检测 dev_plan 外部修改。
- **Skill 质量门禁**：三维评分 + 安全风险 flags。
- **质量**：Rust 通过、tsc 通过、evals 45/46 通过。

完整变更见[变更日志](CHANGELOG.md)。

---

## v3.2.2 更新摘要

工作台能力专项升级（P0-P1）完整落地：任务域接线、截止提醒、搜索补齐、消息沉淀、自动化模型节点、任务模板、重复任务与依赖、全局唤起与命令面板、会话组织。

- **任务域接线**：任务中心内联表单（选归属会话/标题/目标/优先级）；对话页 todo 抽屉「提升为任务(N)」回写 `todos.task_id`；模型工具 `task_create / task_update / task_list` 归入会话内状态。
- **截止提醒**：后端 `automation/deadline` 每 tick 扫描到期任务（宽限 15 分钟，限 50 条），独立开关 `deadline_notify`（默认 true），到期首次提醒写入 `reminded_at`。
- **搜索补齐**：全局搜索新增 tasks / decisions / deliverables 三路；结果按来源分组，任务中心按 `?task=id` 锚定高亮卡，决策跳回对应会话消息。
- **消息沉淀**：任意 AI 消息操作区提供「存为笔记」「建为任务」，笔记带来源引用，任务自动归属当前会话。
- **自动化模型节点**：新增 `model` 节点（provider / model / prompt 必填，输出写入 `${model_output}`），单次 token 上限 clamp [1, 4096]，运行摘要写入 `automation_runs` 表。
- **任务模板**：复用笔记模板存储，新增 `kind=task` 区分；支持"从当前清单保存为模板"与"应用模板到会话"。
- **重复任务与依赖**：任务可配置重复规则（daily / weekday / weekly / monthly / interval），自动化 tick 补生成下一个实例；任务可设置前置依赖，前置未完成时拒绝切换为执行中状态。
- **全局唤起与命令面板**：`Ctrl+Alt+Space` 从任意应用唤起主窗口并打开命令面板（基于 `tauri-plugin-global-shortcut`）；命令面板空查询时展示快捷动作——新建会话、记待办、前往任务中心、前往记忆库。
- **会话组织**：会话可置顶（重启后仍在顶部）与打标签（逗号分隔），侧栏分组标题按标签下拉筛选；全局搜索支持标签 `LIKE` 命中。
- **质量**：Rust 1325 passed、前端 1037 passed、tsc 通过、ESLint 0 errors。

完整变更见[变更日志](CHANGELOG.md)。

---

## 功能

### 对话

- SSE 流式输出，推理过程单独折叠展示，不混入正文。
- 多会话管理；会话可归入项目文件夹，项目与会话均可改名、归档与删除。
- 会话归档：只置 `archived` 标记，消息、记忆、附件、项目归属与更新时间全部保持原样；「归档」页统一为会话/项目工作台，支持搜索、批量恢复与删除二次确认，失败时保留会话并提示重试。
- 会话多选：右键「多选」进入批量模式，可一次归档 / 恢复 / 移入项目 / 删除。
- 项目归档：归档项目会级联归档其会话，恢复时一并恢复。
- 消息级分支树：任一消息可另起分支，分支间独立继续对话。
- 会话内可中途切换模型与服务商，历史消息随之重放。
- Markdown、KaTeX 公式、Mermaid 图表、ECharts 图表四类渲染，均在前端完成。
- 公式容错：以 `latex`、`tex`、`math` 标记的代码围栏会被归一化为块级公式，避免模型用代码块输出公式。
- 选中消息文字弹出复制 / 追问浮条；引用片段以卡片形式显示在提问气泡上方，超过 5 行折叠。
- 消息中的产物路径自动整理为列表视图（文件名、目录、类型、大小、打开/定位），超过 5 条折叠。
- 上下文超预算时自动压缩并持久化：先截断旧工具结果，再把最早轮次交给模型摘要，尾部保留约 55% 预算；压缩水位线单调推进，下一轮直接复用。
- 草稿暂存：切换页面或会话后，输入框文字与待发附件芯片自动恢复。
- 会话状态坞：待决策、待办与一行状态同一时刻只出现一个主卡；决策摘要下沉消息流，自动决策提示并入输入区，错误 / 压缩 / 自动决策统一为 notice。
- 工具状态岛：正文不再渲染普通工具卡片，底部只显示最新一条执行中命令（状态点、工具名、最新输出与耗时），执行结束自动消失；历史输出在检查器「工具流水」中查看。
- 回到最新：停留在历史位置时右侧出现圆形按钮，点击恢复跟随并定位到最新内容；上滚立即暂停跟随，搜索与加载更早消息期间不抢滚动。
- 需求决策：任务开始前或执行中遇到会改变交付方向的选择时，会话底部合并展示 1—3 个关联问题（候选方案、推荐项、自定义补充）；提交后原任务自动继续，也可选择「本次任务由你决定 / 本会话不再询问」。决策卡不是权限审批，写文件、执行命令仍按原审批策略处理。

### 工作台与检查器

- **工具流水**：工具名、参数摘要、耗时与关联任务，点击跳回来源消息；参数与输出脱敏；按会话滚动保留最近 500 条。
- **终端**：内置 xterm.js 多标签终端，支持 PowerShell / cmd / Git Bash；shell 候选、`where` 探测、Git Bash 兜底与路径解析收敛在 `pty/shells.rs` 一处，WSL 发行版仅在系统实际安装时出现。
- **运行**：选择工作区应用（monorepo 可多应用）、填写启动命令与端口，启停 DevServer（同 id 重启、退出清理子进程树），一键运行验证（typecheck / lint / test / build），并汇聚运行时错误。
- **计划**：项目画像（包管理器、是否 monorepo、应用数）、缺失脚本提示、文件变更与模型维护的计划步骤。
- **性能**：预览反馈、缓存命中、终端回显、面板收放等高频动作的样本统计与预算对比。
- 面板宽度可拖拽（240–520 px），收起后由会话头按钮重新展开；辅助功能上支持 `Ctrl+K` 之外的键盘焦点环与「减少动态效果」适配。

### 任务中心与会话组织

- **任务中心**：按归属会话列出目标级任务（标题 / 目标 / 优先级 / 状态 / 阶段），支持内联表单新建、更新状态、删除；步骤清单（todos）可一键提升为目标级任务并回写关联。
- **重复任务**：任务可配置重复规则（daily / weekday / weekly / monthly / interval），自动化 tick 按规则补生成下一个实例（错过只补 1 个，不堆积）。
- **任务依赖**：任务可设置 `blocked_by` 前置任务，前置未完成时拒绝切换为执行中状态。
- **截止提醒**：后端 `automation/deadline` 每 tick 扫描未完成的到期任务（宽限 15 分钟，限 50 条），独立开关可关闭，到期首次提醒写入 `reminded_at` 防重复。
- **任务模板**：复用笔记模板存储，新增 `kind=task` 区分；支持"从当前清单保存为模板"与"应用模板到会话"。
- **会话置顶与标签**：会话可置顶（重启后仍在顶部）与打标签（逗号分隔），侧栏分组标题按标签下拉筛选；全局搜索支持标签 `LIKE` 命中。

### 编程能力闭环

- **计划契约**：把计划中的验收标准归为「命令 / 文件 / 人工」三类，批准时生成可执行验证步骤，并与 typecheck / lint / test / build 按命令去重后合并。
- **设计一致性扫描**：`design_check` 静态扫描 CSS 中的颜色、字号、间距与圆角，令牌定义与 `var()` 引用不算违规，1–3 px 微调豁免；传入本机 dev server 地址时再用隐藏 WebView 做渲染采集（三档视口溢出、控制台错误、a11y），结果在对话内渲染成检查卡。
- **接口契约对比**：解析 TypeScript `export interface` 与 Rust `struct`，做 camelCase ↔ snake_case 归一后双向 diff，报告前端缺字段、后端缺字段、类型与可选性差异。
- **验收闭环**：验证失败可一键把命令与关联文件写入待办；交付清单按场景核对源码、说明、运行方式、截图与报告，缺失项显式提示。
- **项目脚手架**：前端 / 全栈 / 脚本三套模板，生成入口、配置、README 与 `AGENTS.md` 及首次验证命令；写入工作区前自动备份原文件。

### 大项目场景

- 大作业 / 汇报 / 研究三套场景预设：内置待办模板、必备产物类别、建议 Agent 与开场提示，应用时写入会话待办。
- 结构化大纲：1–3 级章节树，支持增删改、锁定、同级上下移、自动编号与 Markdown 导出，可关联最新回复与产物路径。
- 证据表与强制引用：按加入顺序编号，正文 `[n]` 与证据表双向核对，报告类产物静态检查标题层级、图表编号与引用完整性。
- 里程碑与截止时间：会话级里程碑含 `due` 字段，按逾期 / 临近 / 正常 / 完成着色，可从计划任务标题导入。

### 分屏工作区

- 同一路由内并列多个会话面板，可并排对照「提问 — 产物 — 终端」。
- 面板集合持久化到本地，重新打开应用后恢复上次布局。
- 仅剩一个面板时自动回落到单栏会话页，不产生冗余分屏。

### 项目

- 项目把一组会话绑定到本地目录，可设置模型覆盖与项目级共享上下文，会话继承项目设置。
- 项目记忆与共享上下文在记忆中心「项目」视图统一编辑；侧栏项目菜单提供「项目记忆」跳转。
- 工作区根下的 `AGENTS.md`（兼容 `CLAUDE.md`）作为「项目约定」注入每轮请求，上限 32 KB，按路径、修改时间与大小缓存，文件改动后下一轮生效。
- 项目约定只在组装请求时注入，不写入数据库历史。

### 子代理

- `delegate` 把单条子任务交给 Explorer / Worker / Reviewer；`spawn_agents` 一次派发多条，可标记 `background` 脱离主对话并行推进。
- 子代理在 UI 里与正文、普通工具卡片按出现顺序平级排列成一条时间线，同一批委派作为兄弟节点展开。
- 子代理卡片默认单行紧凑标题，展开查看角色、状态、耗时、当前动作、过程历史与结构化 receipt；重启后可从持久化 JSON 还原。
- 整树护栏：`depth ≤ 4`、`≤ 256` 并发任务、`≤ 200` 工具轮次、deadline、读 4 / 写 1 并发闸门、worktree 写隔离、JoinSet 异常退出保护。**整树 token 不限**。
- 运行时刷新节流：终态锁定、等态短路、action 去重，终态后不再产生 UI 更新。
- Worker 在 worktree 隔离下执行，失败后自动回滚隔离目录并合并 diff。

### 自动化工作流

- 后端 `automation/runner` 支持多种节点类型：shell 命令、文件写入、HTTP 请求、等待条件、条件分支、循环、**模型节点**（`model`）。
- **模型节点**：可配置 provider / model / prompt，输出写入 `${model_output}` 变量供后续节点引用；单次 token 上限 clamp [1, 4096]，错误显式抛出不静默重试，运行摘要写入 `automation_runs` 表。
- **截止提醒**：`automation/deadline` 每 tick 扫描到期任务（宽限 15 分钟，限 50 条），独立开关 `deadline_notify`（默认 true），到期首次提醒写入 `reminded_at`。
- **重复任务补生成**：`automation/recurrence` tick 按任务重复规则（daily/weekday/weekly/monthly/interval）补生成下一个实例，错过只补 1 个。
- **运行记录**：每次运行写入 `automation_runs`（状态 / 输出摘要 / 失败原因 / 耗时 / 下次重试时间），前端可查看历史。

### 消息沉淀

- 任意 AI 消息操作区提供「存为笔记」「建为任务」两个动作。
- 「存为笔记」走现有 notes 写入，正文附带来源引用（会话链接）。
- 「建为任务」走 `task_create`，消息正文作为任务 `goal`，自动归属当前会话。
- 来源可追溯：笔记头部带来源引用，任务带 `session_id`。

### 产物与导出

- 模型调用 `present` 工具显式声明交付文件，前端渲染交付列表；正文里出现的路径也会被识别。
- 文件写入采用分块协议（`fs_write_begin` / `fs_write_chunk` / `fs_write_finish`），大文件不一次性占用上下文。
- 会话可导出 Markdown；PDF 通过 WebView 调起系统打印对话框，在打印机中选择「另存为 PDF」。导出前的链接做协议白名单与转义校验。
- 表格与演示文稿导出走 MCP 内置工具（`fs_export_docx` / `fs_export_xlsx` / `slides_export` / `doc_generate`），与命令面不再各留一份实现。

### 统一预览

- 预览弹窗外壳 `PreviewDialog` 统一 Portal 到 `document.body`：窗口居中、锁定背景滚动，`Esc` 在捕获阶段关闭，关闭后焦点回到触发卡片；顶栏与操作栏固定，仅正文滚动。
- PDF（分页）、DOCX（段落结构）、XLSX（工作表标签与单元格）、PPTX（分页与页文本）、ZIP（目录与大小，500 条 / 100 MB 上限）、图片、音视频，共用一套 `PreviewHost` 与操作栏。
- 操作栏只保留真实可达的四个动作：外部打开、定位目录、刷新、复制；不存在保存 / 搜索 / 缩放 / 翻页 / 编辑 / 回滚等占位按钮。
- 二进制预览上限 50 MB；旧版 `doc / ppt / xls` 明确降级为元数据页并提示转存。
- 三种内容来源（交付物、会话附件、附件中心）统一在 `lib/ipc/preview.ts` 内解析。

### 媒体生成与识别

- `image_generate` 调用设置中配置的图像服务商（OpenAI 兼容 `/images/generations`），结果保存到 `outputs/images/` 并登记为图片交付卡。
- `image_compose` 把多张图片合成为一张（拼版 / 对照），用于对比多轮生成结果。
- `slides_export` 把结构化大纲导出为 16:9 的 `.pptx`（标题、要点、可选配图）；失败时回退导出同名 Markdown 大纲，不静默丢内容。
- `ocr_extract` 用 Windows 系统 OCR 读取图片文字，支持中英混排，结果按视觉顺序返回；语言取决于系统已安装的 OCR 语言包。

### 工具与审批

内置约 70 个工具按用途分三类（其中 GUI 自动化 9 个）：

| 类别        | 代表工具                                                                                                                                                                                                                                                                                                                       |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 只读        | `fs_read` `fs_list` `fs_grep` `code_map` `code_search` `file_extract` `zip_list` `doc_search` `doc_read` `doc_list` `design_check` `web_fetch` `sys_overview` `sys_processes` `sys_disks` `sys_networks` `ocr_extract` `get_now` `present` `todo_read` / `todo_write` `task_output` `delegate` `spawn_agents` `agent_status` `agent_worktree` `memory_search` `memory_list` `request_user_decision` `skill_load` `tool_load` |
| 写入 / 执行 | `shell_exec` `test_run` `debug_run` `math_run` `math_check` `novel_project` `paper_search` `fs_write` `fs_edit` `fs_edit_many` `fs_write_begin` `fs_write_chunk` `fs_write_finish` `fs_delete` `fs_export_docx` `fs_export_xlsx` `doc_generate` `image_generate` `image_compose` `slides_export` `diagram_export` `chart_export` `fs_restore` `zip_extract` `task_stop` `memory_upsert` `memory_relation_upsert` `memory_promote` `memory_delete` |
| GUI 自动化  | `ui_list_windows` `ui_find_elements` `ui_screenshot` `ui_wait` `ui_screenshot_diff`（只读、免审批）；`ui_invoke` `ui_set_value` `ui_type_text` `ui_focus_window`（需完全信任） |

- `todo_write`、`present`、`task_output`、`request_user_decision` 只写会话内清单、决策请求或读取后台任务，不改磁盘，因此计入只读类。
- 审批三档：**逐次审批**（默认）、**工作区**（只读与工作区内写入自动放行，shell / 删除 / 越界写入仍询问）、**完全信任**（全部直接执行，并解锁 GUI 动作类工具）。GUI 只读能力（窗口枚举 / 元素查找 / 截图 / 等待 / 对比）在任何档位都免审批。审批结果与调用参数写入本地审计日志，日志对 `sk-`、`ghp-`、`Bearer` 等密钥形态做脱敏。
- 工作区档支持附加自动放行名单，条目可写 `server::tool` 或只写工具名。
- shell 默认只放行只读命令白名单；解释器与写操作被拒绝。格式化、删根、改注册表等高危命令在逐次审批与工作区档下强制人工确认，模型写入的 `confirm` 参数不能替代确认。
- 文件沙箱：相对路径限制在当前会话工作区内，拒绝 `..` 越界；绝对路径可显式操作其他位置；边界比较按路径组件进行，`D:\proj` 不会误判包含 `D:\proj2`。
- 工具规格按需下发：只读工具全量注入；写工具中高频项常驻，低频项（删除、导出、备份恢复、解压）仅在会话历史调用过时注入；GUI 只读工具随内置工具注入，动作类只在「完全信任」档注入。
- 外部 MCP 工具按 server 粒度裁剪：调用过的 server 全量下发，未调用过的按核心子集（`read` / `list` / `search` / `get` / `find` / `think` / `fetch` / `extract`）取前 3 个。

### MCP

- 基于 rmcp 官方 SDK，支持 stdio（子进程）与 Streamable HTTP 两种传输。
- 预置服务，均为运行时经 `npx` 启动，不随安装包分发：
  1. 项目文件 — `@modelcontextprotocol/server-filesystem`
  2. 顺序思考 — `@modelcontextprotocol/server-sequential-thinking`
  3. 联网搜索 — `agent-search-mcp`
  4. 长期记忆 — 已改为内置记忆条目；外部 `server-memory` 默认停用，仅保留 JSONL 导入入口。
- 设置页可增删服务、编辑 JSON 配置、测试连通性、查看工具清单与诊断信息；请求头中的凭据在落盘前经 DPAPI / AES-GCM 加密。
- 外部工具默认按中等风险走确认；工作区档可逐个放行。

### 记忆

- 三层条目化记忆：`memory_entries` 是唯一事实源（scope = global / project / session），`memory.md` 只作渲染副本；条目支持类型、来源、锁定、去重与版本。
- 记忆中心：全局 / 项目 / 会话 / 知识图谱四视图，支持条目增删改、候选收件箱批量接受或拒绝、注入预览（实际 tokens 与被裁剪条目）、条目版本 diff 与回滚。
- 注入由后端 `memory_compose` 统一组装三层记忆块并标注来源，默认预算 300 / 800 / 1500（总量 2600）；超限按降级顺序裁剪并保留锁定条目，前端不再维护重复策略。
- 自动提炼采用候选制：会话条目直接生效，项目 / 全局条目先进入候选收件箱；候选 30 天未确认自动软过期，命中密钥形态的内容不入库。
- 内置记忆 MCP 工具：`memory_search` / `memory_list` / `memory_upsert` / `memory_relation_upsert` / `memory_promote` / `memory_delete`；旧 `server-memory` JSONL 一次性迁移，外部服务默认停用但保留导入入口。
- 外部编辑：`memory.md` 被外部修改时，未在编辑则自动重建条目，正在编辑则给出冲突条并保留双方内容。

### 知识库与文档检索

- 内置 Markdown 笔记，支持标签、预览、全文检索，`Ctrl+S` 保存。
- 11 条预置笔记在首次启动时落盘，随后即为普通笔记，可编辑、可删除，删除后不复活；「导入预置」按章节与表格首行逐条合并，不覆盖已有内容。
- 会话内文档库：解析后的文档切块写入 `doc_chunks`，检索走 FTS5 `trigram` 索引。两字中文查询会展开为 3-gram 的 OR 表达式，再按覆盖率打分，与关键词路结果做 RRF 融合。

### 附件

- 本地解析，不经云端：PDF、DOCX、XLSX（兼容 xls / ods）、PPTX、EPUB、HTML、ZIP 与纯文本 / 图片 / 音视频。
- 附件中心统一管理大小配额、拒绝记录与清理；解析结果以块数与摘要形式注入上下文，不重复注入全文。
- **资产与引用分离**：从附件中心导入到目标会话时，文件先复制到 `attachments/{target_session}/` 再写 `doc_chunks` + FTS 索引；配额按目标会话独立计数；源侧解析失败（扫描版 PDF 无文本）时复用失败快照，不再盲重试。
- 拖拽、粘贴、选择文件与从附件中心导入，四条入口走同一解析与拦截链路（黑名单 + 可执行魔数）。
- 附件中心支持统一预览：图片、文档、ZIP 与音视频均可在原地打开。

### 全局搜索与命令面板

- `Ctrl+K` 或标题栏放大镜唤起居中搜索面板，`Esc` 或点击遮罩关闭。
- **全局唤起**：`Ctrl+Alt+Space` 从任意应用唤起主窗口并自动打开命令面板（基于 `tauri-plugin-global-shortcut`）。
- 检索范围：会话标题、消息全文（FTS5）、`memory.md`、知识库笔记、附件解析内容（文件名 / 摘要 / 提取正文）、任务标题/目标、决策问题/答案摘要、产物文件名/备注、会话标签（`tags LIKE`）。结果按来源分组并支持跳转定位（任务中心按 id 锚定高亮、消息锚定到具体块）。
- **命令面板动作区**：空查询时除最近会话外，还展示快捷动作——新建会话、记待办（当前会话下创建目标级任务）、前往任务中心、前往记忆库。

### 智能体

- 内置多套模板，按对话、文档、开发、创作、运维、学习、工作、通用八类组织，可绑定会话，或仅作为提示词应用一次。
- 内置模板提示词可编辑：同 id 的自定义副本覆盖内置，删除副本即恢复。
- 支持基于基座模板创建变体（追加后缀）与完全自定义模板。
- 存储可选**耦合**（单文件 `agents.json`）或**解耦**（目录多文件 `config.json` / `prompt.md` / `tools.json`），解耦模式下可关联外部文件维护。
- 导入 / 导出走原生另存为对话框；设置页可编辑全局 base prompt，留空恢复默认。

### 工具与上下文加载

- 内置工具按需加载：`skill_load` 按分组（文档 / 表格 / 演示 / 媒体 / 文件 / 系统 / 代理）加载工具规格，只影响每轮注入量，不改变可用能力。
- 外部 MCP 工具按**单个工具**加载：首轮仅下发核心只读子集；完整清单通过 `skill_load` 的 `mcp:<server>` 或 `mcp__<server>__<tool>` 按需加载，工具名统一加命名空间。
- 上下文窗口：会话 `max_context_messages=0` 表示「全部」，只按模型预算裁剪；超预算时后端自动压缩并持久化。
- 同一设置页可设定单次生成的总时长上限（1–1440 分钟），到点只结束本次生成，已输出内容保留。

### 用量与预算

- Token 级用量记录，按日、按会话、按服务商聚合；提供时段热力图、成本估算、按当前计价表复算历史成本，以及 Key 健康度视图。
- 请求预算三层校准：模型名匹配官方 BPE 词表逐 token 计数 → 取本会话最近 10 轮真实值与估算值的中位数作校准系数 → 与上一轮消息比较最长公共前缀，按服务商缓存命中率预估节省量。
- 每条请求在 `session_events` 中留档，`payload` 含 `est_tokens` 与 `breakdown`，可与 `usage_record` 的真实值逐轮对账。

### 设置

- 分组：模型（服务商 / 智能体管理 / 记忆管理）、能力（联网搜索 / 媒体能力）、界面（外观与首页 / 导航菜单）、扩展（MCP 工具）、数据（用量统计 / 存储位置 / 关于）。
- 外观可调整主题、字号与首页提示语；导航菜单可拖拽排序，并可隐藏记忆库、知识库、附件入口。
- 记忆管理可设置自动记忆开关、候选策略、三层 token 预算与 MCP 写入策略（直接生效 / 进候选 / 只读）。
- 存储位置支持整体迁移数据目录，迁移时同步改写数据库中附件记录的绝对路径。

---

## 技术架构

| 层         | 技术                                                                                    |
| ---------- | --------------------------------------------------------------------------------------- |
| 桌面框架   | Tauri 2.12（Rust + 系统 WebView2）                                                      |
| 前端       | React 19 / TypeScript 5.8 / Vite 6 / Zustand 5 / React Router 7                         |
| 后端       | Rust 2024，tokio 1，reqwest 0.13（rustls）                                              |
| 数据库     | SQLite（rusqlite 0.32 bundled），`PRAGMA user_version` 迁移，WAL + `synchronous=NORMAL` |
| 密钥       | Windows DPAPI + AES-GCM 双路径（`provider/keychain.rs`）                                |
| 文档解析   | pdf-extract / docx-rs / calamine / zip / rust_xlsxwriter                                |
| MCP        | rmcp 3（stdio + Streamable HTTP）                                                       |
| Token 估算 | tiktoken 4（纯 Rust，内置多厂商 BPE）                                                   |
| 终端       | xterm.js + 便携 PTY，shell 探测收敛在 `pty/shells.rs`                                   |
| GUI 自动化 | windows 0.62（UI Automation / SendInput / 窗口枚举），仅 Windows 目标                   |
| 媒体       | 图片生成（OpenAI 兼容 HTTP）、演示文稿（ppt-rs）、OCR（Windows.Media.Ocr）              |

架构要点：

- 附件解析、检索排序、流式转发、密钥链、工具调度、子代理运行器都在 Rust 侧完成，前端只负责渲染与交互。
- 生产代码只在 `src/lib/ipc/` 内调用 `invoke`，由 `src/lib/ipc/boundary.test.ts` 守卫生效。
- 子代理运行器采用独立消息循环：`tokio::select!` 同时监听模型流、root cancel、parent cancel、deadline 四支路，任一触发立即返回终态。
- CSP 为白名单制，原始配置：

```text
default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline';
img-src 'self' data: file: blob:; font-src 'self' data:;
connect-src 'self' ipc: http://ipc.localhost;
object-src 'none'; base-uri 'none'; frame-ancestors 'none'
```

- 窗口无系统装饰，标题栏由前端绘制；关闭主窗口隐藏到托盘，而非退出进程。
- 工具调用日志按会话滚动保留最近 500 条；数据库升级前用 `VACUUM INTO` 生成快照，保留最近 2 份。

单轮请求的处理顺序：

1. 前端提交消息、附件元数据、会话预设与工具定义到 `chat_stream`。
2. Rust 侧读取会话历史，经 `memory_compose` 组装全局 / 项目 / 会话三层记忆并标注来源，按预设裁剪上下文，完成 token 估算并写入 `session_events`。
3. 请求发往用户配置的服务商端点，SSE 增量回传，前端边接收边渲染。
4. 模型返回工具调用时，由后端 `dispatcher` 做风险评估与审批判定，执行后把结果作为 tool 消息续接。
5. 若调用 `delegate` / `spawn_agents`，独立 `SubagentContext` 接管：构建任务树、申请读写并发槽、跑独立消息循环、收集 receipt，结果以 `maf-tool` 围栏 JSON 注入主对话流。
6. 回合结束后落库 `messages`、`usage_record`、`tool_call_log`，并同步任务清单与产物登记。

---

## 隐私与安全

| 维度       | 说明                                                                                                |
| ---------- | --------------------------------------------------------------------------------------------------- |
| 数据位置   | 全部本地：SQLite + Markdown / JSON，数据目录可由用户指定并迁移                                      |
| 出网范围   | 仅连接用户配置的模型端点、用户启用的联网搜索后端与 MCP 服务；无遥测                                 |
| API Key    | DPAPI（Windows）加密，辅以 AES-GCM 密钥链，不落明文；`secrets/` 权限收紧为当前用户可读              |
| 文件操作   | 默认工作区沙箱；绝对路径显式放行；路径组件级边界比较                                                |
| 工具执行   | 三档审批；高危 shell 在非完全信任档强制确认；全部调用写审计日志并脱敏密钥                           |
| 附件       | 导入会话即复制到会话目录，物理隔离，配额独立计数                                                    |
| 记忆       | 条目存本地 SQLite，项目 / 全局自动写入先入候选；命中密钥形态的内容不入库，自动记忆可关闭             |
| 子代理     | 整树不限 token，但保留深度（≤4）、并发（≤256）、工具轮次（≤200）、deadline、读写闸门、worktree 隔离 |
| 数据库升级 | 迁移前自动快照（保留最近 2 份），异常可手工回滚                                                     |
| 导出       | 链接做协议白名单与转义校验                                                                          |
| CSP        | 严格白名单，禁止远程脚本与对象嵌入                                                                  |
| 开源       | Apache-2.0，代码可审计                                                                              |

「完全信任」档会解除绝大多数执行前确认，并解锁 GUI 动作类工具（点击 / 写值 / 输入 / 聚焦）；窗口枚举与截图等只读能力不受该档限制。该档只应在你同时信任所用模型与工具输出内容时开启。

---

## 系统要求

- Windows 10 / 11（64 位）
- WebView2 运行时（Windows 11 自带；Windows 10 一般已预装，缺失时安装程序会引导）
- 至少一个 OpenAI 兼容服务商的 API Key
- 联网搜索若使用 Tavily / 博查 / 智谱等后端，需要各自的 Key；SearXNG 需要自建实例地址

---

## 开发与构建

环境：

| 依赖    | 版本                     |
| ------- | ------------------------ |
| Node.js | 18+                      |
| pnpm    | 11（`corepack enable`）  |
| Rust    | 1.90+                    |
| 系统    | WebView2 + MSVC 生成工具 |

脚本（`package.json`）：

| 命令                                         | 作用                                                            |
| -------------------------------------------- | --------------------------------------------------------------- |
| `pnpm dev`                                   | 仅启动 Vite（端口 1420）                                        |
| `pnpm build`                                 | `tsc -b` + `vite build`                                         |
| `pnpm preview`                               | 预览前端构建产物                                                |
| `pnpm test`                                  | 运行全部前端单元测试与属性测试                                  |
| `pnpm run test:coverage`                     | 覆盖率并校验阈值（低于基线即失败）                              |
| `pnpm run lint` / `pnpm run lint:fix`        | ESLint（类型感知 + hooks + a11y）                               |
| `pnpm run format:check` / `pnpm run format`  | Prettier，只检查本次改动的前端文件                              |
| `pnpm run docs:lint` / `pnpm run docs:links` | 文档格式与坏链检查                                              |
| `pnpm run check:version`                     | 校验 `package.json` / `Cargo.toml` / `tauri.conf.json` 版本一致 |
| `pnpm run check:bundle`                      | 前端产物体积预算（需先 `pnpm build`）                           |
| `pnpm run quality`                           | 一键质量巡检（`scripts/quality.ps1`）                           |
| `pnpm audit`                                 | `pnpm audit --audit-level=high`                                 |
| `pnpm tauri dev`                             | 开发模式（Vite 热更新 + Tauri 窗口 + Rust 增量重编译）          |
| `pnpm tauri build --no-bundle`               | Release 前端构建、Rust release 编译，跳过安装包                 |
| `pnpm tauri build`                           | Release 前端构建、Rust release 编译、NSIS / MSI 打包            |

完整检查清单见[质量命令清单](docs/reference/quality-commands.md)，改动后要跑哪些命令见[构建与验证](docs/how-to/build-and-verify.md)。

打包产物位于 `src-tauri/target/release/bundle/`（NSIS 安装包、MSI、可执行文件等）。

测试：

```bash
cd src-tauri
cargo test                                  # Rust 单元与集成测试
cargo fmt --all -- --check                  # 格式检查
cargo clippy --lib --all-targets -- -D warnings  # 静态检查
cd ..
node node_modules/typescript/bin/tsc -b     # 类型检查
node node_modules/vitest/vitest.mjs run     # 全部前端单元测试与属性测试
node node_modules/eslint/bin/eslint.js src  # 前端静态检查（error 必须为 0）
node node_modules/@tauri-apps/cli/tauri.js build --no-bundle  # Release 构建
```

---

## 配置模型服务商

1. 打开 **设置 → 模型服务商**，选择内置模板（OpenAI / DeepSeek / Kimi / 通义千问 / 智谱 GLM）或新增 OpenAI 兼容服务商。
2. 填入 API Key，Key 立即经 DPAPI 加密写入本地密钥链。
3. 拉取模型列表并勾选启用。
4. 同一服务商可配置多个 Key，按轮换与故障转移策略使用。

联网搜索在 **设置 → 联网搜索** 中配置，支持博查、智谱 BigModel、DeepSeek 搜索、SearXNG、Tavily 五种后端。

---

## 项目结构

```text
myAgent/
├── index.html
├── package.json
├── vite.config.ts
├── docs/                          # 四象限文档（tutorials / how-to / reference / explanation）
├── src/                           # 前端
│   ├── app/                       # 路由与外壳
│   ├── components/                # 标题栏、侧栏、时间线、子代理卡片、检查器、终端、预览
│   ├── hooks/                     # 通用 hooks
│   ├── lib/                       # IPC 唯一入口、时间/体积工具、导出、开发工作台运行器
│   ├── pages/                     # chat / workspace / memory / notes / attachments / settings
│   ├── stores/                    # Zustand 状态（会话 / 消息 / 子代理 / 服务商 / 记忆 / UI）
│   └── styles/                    # 按域拆分的 CSS 与设计令牌
└── src-tauri/
    ├── tauri.conf.json
    └── src/
        ├── commands/              # IPC 命令（provider / mcp / memory / attachment / terminal / devserver / ...）
        ├── db/                    # SQLite schema、迁移、查询
        ├── provider/              # 服务商模板、Key 轮换、DPAPI、模型卡、计价
        ├── mcp/                   # MCP 客户端、内置工具、审批与安全策略
        ├── subagent/              # 子代理 manager / runner / scheduler / policy / worktree / receipt
        ├── attachment_assets/     # 附件资产与引用分离
        ├── agents/                # 内置智能体模板与存储
        ├── pty/                   # 便携 PTY 与统一 shell 探测
        ├── memory/                # 记忆条目、渲染副本、迁移、监听与 compose
        ├── decision/              # 需求决策工具、等待通道与持久化
        ├── websearch/             # 搜索引擎、抓取、正文提取
        ├── retrieval.rs           # 3-gram 展开、覆盖率打分、RRF
        ├── gui/                   # UI Automation 工具
        ├── doc/                   # 文档库切块与索引
        └── settings.rs
```

---

## 数据存储

默认数据目录在应用数据文件夹内，可在设置中迁移：

```text
data/
├── metaagent.db                 # 会话、消息、分支、用量、索引、产物
├── settings.json
├── provider_templates.json
├── mcp-approval.json            # 审批档与自动放行名单
├── agents.json                  # 耦合模式下的自定义智能体
├── secrets/                     # DPAPI / AES-GCM 加密的凭据
├── conversations/<id>/
│   ├── memory.md                # 会话记忆渲染副本
│   └── memory.versions/         # 整篇快照
├── projects/<id>/memory.md      # 项目记忆渲染副本
├── global-memory.md             # 全局记忆渲染副本
├── notes/                       # 知识库 Markdown
└── attachments/<session>/       # 会话级附件资产
```

主要数据表：

| 表                                   | 用途                              |
| ------------------------------------ | --------------------------------- |
| `sessions` / `messages` / `branches` | 会话、消息、分支树                |
| `projects` / `tasks` / `todos`       | 项目、任务、待办                  |
| `usage_record`                       | 每请求真实 token 与费用           |
| `session_events`                     | 请求 / 工具 / 交付等事件留档      |
| `tool_call_log`                      | 工具调用记录（按会话滚动 500 条） |
| `deliverables`                       | 交付产物登记                      |
| `memory_entries` / `memory_relations` | 三层记忆条目与关系（唯一事实源）  |
| `memory_entry_versions` / `memory_audit` | 条目级版本与写入审计           |
| `memory_versions`                    | 整篇 `memory.md` 快照             |
| `decisions`                          | 需求决策请求、答案与状态          |
| `notes`                              | 知识库笔记                        |
| `doc_chunks` / `doc_chunks_fts`      | 文档块与 FTS5 trigram 索引        |

迁移全自动且幂等：磁盘 `user_version` 落后时按版本顺序补迁移，存量数据回填；索引表缺失或分词器过旧会重建。数据库升级前自动 `VACUUM INTO` 快照（保留最近 2 份），异常可手工回滚。

记忆以 SQLite 条目为事实源并渲染为 `memory.md`，外部修改会在未编辑时自动采纳；笔记为纯文本，可用任意编辑器修改。备份整个数据目录即可迁移全部数据。

---

## 快捷键

| 快捷键               | 作用                      |
| -------------------- | ------------------------- |
| `Ctrl + K`           | 打开全局搜索 / 命令面板   |
| `Ctrl + Alt + Space` | 全局唤起主窗口并打开命令面板 |
| `Ctrl + S`（笔记页） | 保存笔记                  |
| `Esc`                | 关闭搜索面板 / 取消重命名 |

鼠标操作：双击会话标题重命名；左键双击托盘图标打开小窗；左键单击托盘图标无动作；右键托盘图标弹出自定义菜单（显示主窗 / 小窗 / 退出）。

---

## 已知限制

- 仅提供 Windows 构建；GUI 自动化依赖 Windows UI Automation。
- 附件解析不做 OCR：扫描件 PDF（纯图片）只能提取内嵌文本层；需要读取图片文字时，把图片单独拖入会话后用 `ocr_extract` 识别。
- 会话导出 PDF 依赖系统 WebView2 打印，分页与字体由系统渲染决定，不同机器可能略有差异。
- 用量成本估算基于内置计价表，自定义端点需手动维护单价，否则按 0 成本统计。
- 工具调用日志按会话保留 500 条，超出后最早的记录被覆盖。
- 检查器「性能」页需要真实使用积累样本，新装环境下会显示「无样本」，不计为未通过。

---

## 第三方致谢

感谢下列项目及其维护者、贡献者。许可证按当前锁定的依赖元数据归类；完整声明见 [NOTICE](NOTICE)，许可证文本以各组件原项目为准。

| 组件                                                                                                                                                                                                                                                         | 许可证              | 用途或引用范围                                                        |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------- | --------------------------------------------------------------------- |
| [Tauri](https://github.com/tauri-apps/tauri) / @tauri-apps/api / tauri-plugin-global-shortcut | Apache-2.0 OR MIT   | 桌面窗口、系统能力、前后端 IPC 与全局快捷键                            |
| [React](https://github.com/facebook/react)、React DOM、[React Router](https://github.com/remix-run/react-router)、[Zustand](https://github.com/pmndrs/zustand)、[Virtua](https://github.com/inokawa/virtua)、[dnd-kit](https://github.com/clauderic/dnd-kit) | MIT                 | 界面、路由、状态、长列表与拖拽排序                                    |
| [TypeScript](https://github.com/microsoft/TypeScript)                                                                                                                                                                                                        | Apache-2.0          | 前端类型系统                                                          |
| [Vite](https://github.com/vitejs/vite)                                                                                                                                                                                                                       | MIT                 | 前端开发服务器与构建                                                  |
| [ECharts](https://github.com/apache/echarts)                                                                                                                                                                                                                 | Apache-2.0          | 图表渲染                                                              |
| [xterm.js](https://github.com/xtermjs/xterm.js)                                                                                                                                                                                                              | MIT                 | 内置终端渲染                                                          |
| [react-markdown](https://github.com/remarkjs/react-markdown)、remark-gfm、remark-math、rehype-katex、[KaTeX](https://github.com/KaTeX/KaTeX)、[Mermaid](https://github.com/mermaid-js/mermaid)                                                               | MIT                 | Markdown、公式与图表渲染                                              |
| [pdfjs-dist](https://github.com/mozilla/pdf.js)                                                                                                                                                                                                              | Apache-2.0          | PDF 预览渲染                                                          |
| [highlight.js](https://github.com/highlightjs/highlight.js)                                                                                                                                                                                                  | BSD-3-Clause        | 代码高亮                                                              |
| [SQLite](https://sqlite.org/) / [rusqlite](https://github.com/rusqlite/rusqlite)                                                                                                                                                                             | Public Domain / MIT | 本地数据库                                                            |
| [tokio](https://github.com/tokio-rs/tokio)                                                                                                                                                                                                                   | MIT                 | Rust 异步运行时                                                       |
| [reqwest](https://github.com/seanmonstar/reqwest)、[serde](https://github.com/serde-rs/serde)、[futures](https://github.com/rust-lang/futures-rs)                                                                                                            | MIT OR Apache-2.0   | 网络、序列化与异步组合                                                |
| [rmcp](https://github.com/modelcontextprotocol/rust-sdk)                                                                                                                                                                                                     | Apache-2.0          | MCP Rust SDK                                                          |
| [docx-rs](https://github.com/bokuweb/docx-rs)、[calamine](https://github.com/tafia/calamine)、[pdf-extract](https://github.com/jrmuizel/pdf-extract)                                                                                                         | MIT                 | DOCX、表格与 PDF 文档解析                                             |
| [image](https://github.com/image-rs/image)、[rust_xlsxwriter](https://github.com/jmcnamara/rust_xlsxwriter)                                                                                                                                                  | MIT OR Apache-2.0   | 图像与 XLSX 处理                                                      |
| [ppt-rs](https://crates.io/crates/ppt-rs)                                                                                                                                                                                                                    | Apache-2.0          | 生成 `.pptx` 演示文稿                                                 |
| [MCP 官方参考服务器](https://github.com/modelcontextprotocol/servers)                                                                                                                                                                                        | MIT                 | 项目文件 / 长期记忆 / 顺序思考服务，运行时经 npx 启动，不随安装包捆绑 |
| [agent-search-mcp](https://github.com/lennney/agent-search-mcp)                                                                                                                                                                                              | Apache-2.0          | 联网搜索服务，运行时经 npx 启动，不随安装包捆绑                       |
| [Cherry Studio](https://github.com/CherryHQ/cherry-studio)                                                                                                                                                                                                   | AGPL-3.0            | 仅参考服务商管理与桌面助手架构思路，未复制代码或资源                  |

其余直接与间接依赖的版本和许可证以 `package.json`、`pnpm-lock.yaml`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock` 及依赖元数据为准。

---

## 许可证

Copyright 2026 梧桐吾桐及其团队

本项目基于 [Apache License 2.0](LICENSE) 开源，衍生与引用关系见 [NOTICE](NOTICE)。
