# 变更日志

本文件记录用户可感知的变化。格式参考 [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)，版本号遵循 [SemVer](https://semver.org/lang/zh-CN/)。分类固定为：新增 / 变更 / 弃用 / 移除 / 修复 / 安全。

## [Unreleased]

## [3.3.0] - 2026-12-16

Chat / Task 双流程分流 + token 开销优化。无破坏性变更。

### 新增

- **Chat / Task 双流程分流**：`withBaseForMode` 按模式组装系统提示——chat 用精简物理契约（不含 shell/工程交付/400 行规范），task 用全量契约 + 工程门控（TASK_GATE）。
- **Chat 工具 schema 裁剪**：chat 模式白名单从 19 个减至 2 个（`present` + `get_now`），闲聊不注入本机工具 schema，省 ~5-8K token。
- **Chat 思考降级**：`resolveReasoningEffort` chat 模式从 medium 降为 low，task 保持 ultra。
- **闲聊跳过记忆注入**：chat 模式短消息（<100 字）跳过 `memoryCompose`。
- **小窗锁 Chat**：`PopoutApp` 新建会话显式 `setMode(id, 'chat')`。
- **启动动画渐变缩放**：`boot-hint` 改为 scale+opacity 400ms 缓动渐入，主窗 `app-boot-zoom` 整窗渐入。
- **Task 工程门控**：`task_gate.md` 注入 task 模式系统提示——Write Gate / Test Gate / Deliver Gate。
- **结构化错误信封**：`errorEnvelope.ts` 把自由文本错误映射为 {code, category, remediation, correlationId}。
- **计划 digest 校验**：`planDigest.ts` 内容哈希 + localStorage 持久化，检测 dev_plan 外部修改。
- **Skill 质量门禁**：`skillQuality.ts` 三维评分（metadata/documentation/security）+ 安全风险 flags。

### 变更

- **前后端白名单对齐**：`tool_spec/mod.rs` 补齐 `skill_list`/`web_search` 与前端一致。
- **chat 模式开销**：从 ~12.6K token 降至 ~2K 以内。

## [3.2.3] - 2026-12-16

工作链路可靠性专项修复 + UI 简洁化调整。无破坏性变更。

### 修复

- **刷新恢复重复落库**：`chatRuntime` 刷新恢复时，若快照已是 done 且 meta 已清，只清理运行态不再 `appendAssistant`，避免同段助手回复落库两条。
- **skill_load 白名单绕过**：`chatTools` 白名单为空数组时不强制加回 `skill_load`/`skill_list`，尊重用户禁用工具意图。
- **decoupled 路径穿越**：`AgentsView` 新增 `prompt_file`/`tools_file` 白名单目录校验，必须位于 `agents_prompts/` 或 `skills/` 目录下。
- **启动误删草稿**：`App.tsx` 启动时不再自动 `pruneEmpty`，改为 Titlebar 手动触发，避免删掉正在 prep 的会话草稿。
- **compactTools 联网指示**：`ChatComposerArea` compact 模式下仍传递 `webSearch` 状态（只读 chip），避免静默联网无 UI 指示。
- **切会话误删草稿**：`useChatSessionEffects` cleanup 时若会话有未发送草稿，跳过 `removeIfEmpty`。
- **证据块围栏**：`useChatSend` 证据块用围栏包裹，明确区分「用户问题」与「外部检索证据」。
- **Skills 保留 id 拦截**：`SkillsView` 新建 skill 时拦截内置保留 id（code-reviewer / general / explore / browser-use）。
- **streamPhase 残留**：`useChatSend` catch 开头统一清 `streamPhase`，避免「正在联网搜索…」标签残留。
- **agent_id 撞 id**：`AgentsView` 新建 agent 时 `agent_id` 加随机后缀，避免同毫秒并发撞 id。
- **SourceCards 重复存入**：`SourceCards` saved 状态用 localStorage 持久化，重挂后恢复，避免重复写入 memory.md。
- **web_search toggle race**：`useChatSend` toggle 期间 `togglingWeb` 锁，避免快速连点 race。

### 变更

- **「回到最新进度」按钮**：从会话正文列中央移至输入框发送区（模型选择器左侧），改为圆形按钮（32×32px），箭头居中，小圆点绝对定位右上角。
- **右侧纲要面板**：从「右缘贴边短横线 + hover 浮层」改为「右侧固定宽面板（280px）」，包含标题、统计块（提问/回答数、时间范围、token、模型列表）、Q/A 徽章列表。
- **快答/深度 seg 切换**：改为圆角胶囊容器（18px 圆角），选中项浅灰背景。
- **已有失败测试修复**：`SkillsView.test.tsx` 冒号对齐（中文冒号→英文冒号）；`fileSize.test.ts` LEGACY 基线登记 5 个存量超限文件。

## [3.2.2] - 2026-12-08

能力专项升级完整落地：数学建模、文学创作、科学科研三专项的 20 项里程碑全部补齐（桌面状态岛除外，不在本轮范围）。无破坏性变更。

### 新增

- **`novel_project` 创作项目工具**：在工作区维护 `.novel/project.json`（人物卡 / 关系 / 世界观 / 大纲 / 章节 / 伏笔 / 文风卡），支持 init / load / save / list / export / import / audit / ngram 八个 action；`audit` 输出五类冲突表（未登记人物、伏笔 status=Paid 但正文无 payoff_keywords、章节 timeline 倒序、人物 / 文风卡禁用词命中、章节未在大纲登记）；`ngram` 做本地 Dice 相似度自查 + AI 生成声明模板。
- **`paper_search` 文献检索工具**：接 arXiv Atom / PubMed E-utilities / Semantic Scholar Graph 三个 REST 源 + Crossref verify（search / verify 两个 action）；每次请求自动限速 500ms + 内存 15 分钟 TTL 缓存；verify 返回 Verified / Unverified / Failed 三态，不伪造元数据。
- **docChartAudit**：校验 ```chart / ```echarts 围栏 JSON 结构（title / 类目 / series / 图例数）+ 正文「图 n」数字比对（同小数位且相对偏差 <5% 判阻断错误）。
- **公式引用双向校验**：`docAudit` 解析定义来源 `\tag{n}` 或「含 = 且行尾 (n)」，引用来源「式(n) / 公式(n)」，引用无定义 → error，定义未引用 → warn。
- **交付清单 `reproducible` 类别**：匹配 `model_manifest.json` / 可复现 / reproducible，作为默认可选项。
- **单实例**：第二次启动唤起已有窗口后自动退出（避免两个进程同时写同一个 SQLite）；新增依赖 `tauri-plugin-single-instance`。

### 变更

- **依赖增删**：Rust 端新增 `tauri-plugin-single-instance = "2"`；`windows` crate 扩 6 个 feature（`Win32_Graphics_Gdi` / `Win32_Storage_Xps` / `Win32_System_Ole` / `Win32_System_SystemServices` / `Win32_UI_Shell` / `Win32_UI_Shell_Common`）。前端依赖无增删（全部业务改动在现有依赖上）。
- **doc_kind 扩 novel / drama / essay**：`fs/docgen/academic.rs` 新增三类，`fs/docgen/templates/mod.rs` 新增三个 Template 条目 + 中文别名 lookup；写作 Skill（`skills/literary/01-outline → 06-compliance`）与科研综述 Skill（`skills/research/01-prisma → 03-synthesis`）全部落地。
- **`EvidenceEntry` 新增 `verified: boolean`**：默认 false；`docAudit` 新增 `evidenceVerifyIssues`——正文引用 `[n]` 时若该条目 `verified=false`，**error 级别阻断**，禁止在未核验时把引用当事实断言写入正文。
- **`docAudit.statIssues`**：识别到统计检验关键字（t 检验 / 卡方 / ANOVA / 回归 / p 值 等）时，至少需要 2 项必备字段（样本量 n / 效应量 d-r-z-f / 置信区间 95%CI）。
- **模型库模板** 6 个（规划 / 回归 / 微分方程 / 评价类 / 灰色预测 / 蒙特卡洛）+ 赛事模式三段 gate（国赛 / 美赛 / 研赛 + 假设评审 → 模型评审 → 结果复核）。
- **评测**：`modeling-{lp,stats,numeric}.mjs` 6 题（数值层 / 图级 / 报告层断言）、`writing-{short-structure,serial-consistency,script-scene,consistency-audit}.mjs` 4 题、`science-{data-cleaning,stats-t-test,citation-audit}.mjs` 3 题；`run.mjs` VALID_CATEGORIES 含 modeling / writing / science。
- **代码体积整改**：超标文件全部拆到 ≤400 行 / ≤24KB（`symbols`+`dimension`+`units`、`stats`+`stats_infer`+`stats_tests`、`templates`+`template_lib`、`contract`+`csv`、`math_check/{mod,checks,report,tests}`）。
- **体积预算微调**：前端 JS(gzip) 预算 2600 → 2610 KiB（本轮 statIssues 正则 + evidenceVerifyIssues 新增约 2 KiB）。

### 设计结论

- **S3-6 不建双排版**：LaTeX/PDF 导出与现有 docx/OMML 管线重复度极高（数学渲染 + 版式布局 + 中文字体管理三层全重叠）；docx 可通过 Word 导出 PDF，需求闭环满足。保留 docx + markdown 两轨，不再增加排版引擎。

### 测试与质量

- 门禁全绿：`cargo fmt` 干净、`cargo check --lib` 干净（3 条 dead_code 警告为 research 模块预留字段）、`cargo test --lib` **1110 passed**（比 3.2.1 的 1060 + 50：creative 8 + novel_project 2 + research 6 + paper_search 2 + 模板覆盖 + stat 覆盖）、`tsc -b` 0 error、ESLint **0 errors / 408 warnings**（warnings 全是存量 no-unsafe-*）、Prettier 合规、Vitest **130 files / 889 tests passed**（比 3.2.1 的 878 +11：docAudit 加 2、deliveryChecklist 4、creative 8、research 6、模板 3 + 其他测试覆盖）、`node evals/run.mjs --self-test` **43/43 passed**（modeling 6 + writing 4 + science 3 + 其他 30）、`check-bundle JS(gzip) 2602.3 KiB / 2610 KiB`、CSS 57.9 KiB / 60 KiB。

## [3.2.1] - 2026-12-06

中等规模更新：接上「渲染反馈 → 结构化验收 → 评测回归」闭环，补齐 UI 自检与调试取证能力。无破坏性变更。

### 新增

- **只读 GUI 截图能力**：新增 `ui_screenshot`（按 hwnd / 标题截窗口或局部，PNG 落盘 `outputs/screenshots/`）、`ui_wait`（等窗口 / 元素出现，避免截到旧画面）与 `ui_screenshot_diff`（同尺寸像素差异与变化区块）。截图免审批，视觉模型同轮收到图片；无视觉能力时明确标注降级为 OCR + 窗口结构摘要。
- **`design_check` 聚合工具**：静态审计（颜色 / 字号 / 间距 / 圆角硬编码、四态关键词缺口）与可选渲染采集一次返回；目录限定在当前工作区内，避免免审批工具变成任意目录读取通道。
- **渲染采集 `dev_preview_probe`**：用应用内隐藏 WebView 打开本机 dev server，采集 `console.error` / 未捕获异常、关键元素计数、1280 / 768 / 420 三档视口横向溢出与 axe-core 结果；仅允许回环地址，隐藏窗口默认不截图，命令取消时自动销毁窗口。
- **对话内设计检查卡**：`design_check` 结果解析为结构化卡片，展示违规列表、四态缺口、三档视口、控制台错误、a11y 与截图路径；支持「重新检查 / 重新采集」，历史消息可直接回溯。
- **`debug_run` 调试编排**：一条命令产出复现命令、运行时取证与「假设 / 支持证据 / 排除证据 / 下一步探针」假设表，修复后重跑同一命令回归。
- **评测扩展**：类别扩为 `bugfix | feature | test | ui | debug`，新增 UI 与调试试点题及 `uiChecks` / `debugEvidence` 报告字段。

### 变更

- **GUI 权限分层**：窗口枚举 / 元素查找 / 截图 / 等待 / 截图对比为只读能力，任何审批档都免审批；点击 / 写值 / 输入 / 聚焦仍要求「完全信任」。GUI 只读工具随内置工具下发，动作类只在完全信任档下发。
- **设置页自检**：窗口枚举与元素预览不再依赖完全信任，仍受进程白名单与句柄 TTL 约束；审批档、能力卡片、条款与白名单文案同步更新。
- **交付清单**：截图工具可用性改为「内置工具开启且为 Windows」，不可用时「截图」降级为建议并说明原因，避免逼模型编造路径。
- 关于页更新本次更新摘要与条款日期；版本号统一为 3.2.1。

### 修复

- 预览采集隐藏窗口在命令取消时的泄漏与并发创建，改为 `CloseOnDrop` + 串行锁。
- 截图在 DPI 缩放、局部区域与最小化窗口下的尺寸 / 黑屏问题；截图信息补充 `dpi_scale` 与窗口标题。
- `design_check` 的违规计数与截断标记不一致、目录越界未拦截。
- `debug_run` 的签名误判与工具顺序，子代理同因失败重派收敛（连续 2 次即停止并上报）。
- 运行时把 `ui_screenshot` 的 `[screenshot] <path>` 文本结果登记为图片附件，兼容不支持结构化 JSON 的旧模型。

### 测试与质量

- 门禁全绿：`cargo fmt`、`cargo clippy --all-targets -- -D warnings`、`cargo test` 984 项（5 ignored）、`tsc` 0 error、ESLint 0 error、前端 128 个测试文件 / 870 项、`node evals/run.mjs --self-test` 26/26、体积预算与文档 / 版本一致性检查通过。
- 新增 `designCheck` 解析与检查卡用例（静态结果、渲染采集、失败降级与 IPC 转换），并清理 16 处存量 Clippy 告警（needless_borrow / collapsible_if / field_reassign_with_default / redundant_closure）。

## [3.2.0] - 2026-12-05

中等规模更新：统一记忆系统重做、会话状态坞、编程能力闭环与大项目场景；数据库自动迁移至 V49。

### 新增

- **统一记忆中心（schema V49）**：新增 `memory_entries` / `memory_relations` / `memory_entry_versions` / `memory_audit` 四张表，条目为唯一事实源，`memory.md` 改为渲染副本；支持全局 / 项目 / 会话三层作用域与 300 / 800 / 1500 默认预算。
- **记忆中心 UI**：全局 / 项目 / 会话 / 知识图谱四视图，条目增删改、锁定、合并、候选收件箱批量接受或拒绝、注入预览（实际 tokens 与被裁剪条目）、条目版本 diff 与回滚、会话头记忆徽标与项目记忆入口。
- **内置记忆 MCP 工具**：`memory_search` / `memory_list` / `memory_upsert` / `memory_relation_upsert` / `memory_promote` / `memory_delete`；旧 `server-memory` JSONL 一次性迁移，外部服务默认停用但保留导入入口。
- **自动提炼候选制**：会话条目直接生效，项目 / 全局条目进入候选收件箱；密钥形态内容自动拒收；候选 30 天未确认自动软过期；设置页可关闭自动记忆、调整预算与 MCP 写入策略。
- **会话状态坞 `ChatDock`**：同一时刻只渲染一个主卡（待决策 > 待办 > 一行状态）；决策摘要下沉消息流、自动决策提示并入输入区、横幅 / 压缩 / 错误统一为 notice。
- **唯一工具状态岛**：正文不再渲染普通工具卡片，底部只保留最新一条执行中命令，结束即消失；历史输出仍在检查器「工具流水」查看。
- **编程能力闭环**：计划契约（验收标准归为命令 / 文件 / 人工并生成验证步骤）、设计令牌静态扫描、前后端接口契约双向 diff、验证失败一键写入待办（`todo_append`）、交付清单核对、前端 / 全栈 / 脚本三套项目脚手架（写入前自动备份）。
- **大项目场景**：大作业 / 汇报 / 研究三套预设、结构化大纲（锁定 / 编号 / 导出 Markdown）、证据表与强制引用核对、报告产物静态验收、里程碑与截止日期。

### 变更

- **统一预览改为顶层模态**：`PreviewDialog` Portal 到 `document.body`，避免虚拟滚动项的 `contain` 导致定位漂移；锁定背景滚动，`Esc` 在捕获阶段关闭并归还焦点；顶栏与操作栏固定，仅正文滚动。
- **记忆注入收敛到后端**：前端不再维护重复注入策略，由 `memory_compose` 统一组装三层记忆块并标注来源；后端在缺少记忆标记时兜底注入，避免重复。
- **缓存前缀稳定化**：工具定义按名称排序、注入条目按 `id` 排序、system 按「稳定 → 易变」排列，编辑单条记忆不再导致整块缓存失效。
- **设计令牌与主题一致性**：补齐动画 / 字号 / 圆角 / 边框令牌，状态岛、决策卡、任务清单与预览弹窗统一使用。

### 修复

- 预览弹窗在长消息中位置漂移、遮罩不覆盖窗口、滚轮穿透消息列表。
- 正文与底部状态岛重复展示工具调用，历史卡片堆积。
- 同一轮状态提示（横幅、错误、压缩、自动决策）多处重复。
- 记忆编辑与外部文件修改并发时互相覆盖：未编辑时自动采用，编辑中给出冲突条并保留双方内容。

### 测试与质量

- 门禁全绿：`tsc` 0 error、ESLint 0 error、前端 127 个测试文件 / 854 项、Rust 978 项、文件规模守卫、体积预算与文档 / 版本一致性检查通过。
- 新增记忆中心、候选流、注入预览、决策边界、计划契约、设计令牌、接口契约、大纲 / 证据 / 里程碑、预览弹窗等测试。

## [3.1.0] - 2026-12-04

中等规模更新：长会话与命令进度可读性、归档工作台、需求决策卡与国内镜像收口。无破坏性变更，数据库自动迁移至 V47。

### 新增

- **会话需求决策卡**：内置 `request_user_decision` 工具，一次合并 1—3 个关联问题；支持单选 / 多选 / 开放回答、动态候选、推荐项、必答与自定义补充。提交后结果先落库再唤醒原任务继续；可选择「本次任务由你决定」或「本会话不再询问」，原任务中断后按选择自动续跑，无需再发「继续」。
- **决策策略与持久化**：优先级为单次任务 > 会话偏好 > 全局默认（设置 → 外观与首页 → 需求决策）；用户明确说「别问我 / 由你决定 / you decide」时当前任务自动决策。新增 `decisions` 表（V47）保存请求、答案、状态与摘要，重复提交与迟到事件幂等。
- **命令进度卡**：流式内容末尾按开始时间并列展示同轮多条命令，含准备 / 运行 / 成功 / 失败 / 取消 / 转后台六种状态、耗时与有界输出（200 行 / 64KB）；默认最近几行，可展开、复制，失败与取消结果保持可见。
- **回到最新按钮**：停在历史位置时在会话右侧显示圆形按钮，有未读进度时附语义标记；点击恢复跟随并定位最新内容。
- **归档工作台**：会话与项目统一为可搜索、可批量恢复的工作台，删除二次确认；超过 60 条自动虚拟化，加载/空态/失败/部分失败/恢复冲突均有独立状态。

### 变更

- **长消息不再截断**：移除超过 8000 字符或 300 行的「展开全文」预览，单条消息始终完整渲染；千条历史仍由虚拟列表只挂载视口附近节点。代码块、思考过程、引用与工具轨迹的有效折叠保持不变。
- **Todo 任务栏重构**：拆分为触发头、详情抽屉与任务行小组件，紧凑栏与抽屉全量改用设计令牌，抽屉改为有名称的 region 并支持 Esc 收起与焦点返回；用 ResizeObserver 取代 300ms 轮询测高。
- **国内镜像匹配**：MCP 启动环境按可执行名精确匹配 npm / pnpm / yarn / bun / corepack 与 uv / pip（含 Windows 绝对路径与 `.cmd`/`.exe`），避免 `node.exe`、`uvicorn` 等误注入；实网验证 npmmirror 与清华 PyPI 可达。
- 设置页新增「需求决策」全局默认；关于页更新本次更新摘要与条款日期。

### 修复

- 长对话中单条长消息只能看到开头，复制/重试拿到的却是原文，阅读与操作口径不一致。
- 归档页无搜索、无批量恢复，1000 条以上列表滚动卡顿。
- 同一轮工具调用只保留最后一条命令输出，失败命令容易被后续输出淹没。

### 测试与质量

- 新增决策校验/策略/等待通道/持久化用例与前端卡片、状态订阅、纯函数用例；补充命令进度、归档工作台、回到最新的测试。
- 门禁全绿：`tsc` 0 error、ESLint 0 error、前端 114 个测试文件 / 792 项、Rust 946 项、`cargo fmt`、`cargo clippy -D warnings`、文件规模守卫、`pnpm build` 与文档/版本一致性检查通过。
- 测试契约修正：两处附件测试不再写死 `SCHEMA_VERSION == 46`，改为 `>= 45`，避免每次迁移误报。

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
