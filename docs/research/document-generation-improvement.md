# 文档生成能力专项调研与改进报告

> 状态：六批改进已全量实施，自动回归、生产构建与 Windows 实机复测完成
> 日期：2026-12-03（实施与复测）
> 范围：公文体、学术/Nature 体、报告写作参考、图表交付、会话记忆与应用进程开销
> 结论先行：批准的六批能力均已落地，普通 `official`、中文字体、聊天热路径与 MCP 启动时机保持既定边界；4 个预置 MCP 已确认缓存直启，按原表同口径空闲内存约 **441.1MB**，完整进程树口径另列于 7.4。

---

## 一、调研来源

| 来源 | 用途 |
|---|---|
| 《2026 公文排版速查版（GB/T 9704-2012 现行有效）》（用户提供链接） | 公文页面、字体、层级、版头/版记/页码等实操规则 |
| Nature — Formatting guide for authors | 摘要段落、篇幅、参考文献、Methods、图注、Extended Data |
| Quarto Manuscripts / 扩展目录 | 学术稿件结构、交叉引用、引用与 `reference.docx` 范式 |
| Pandoc、pandoc-crossref、CSL Styles、Manubot | 高质量报告/论文的可复用工程实践 |
| 现有代码：`src-tauri/src/fs/docgen/**`、`mcp/builtin/media/**`、`src/lib/memoryInject.ts`、`src-tauri/src/mcp/**` | 能力基线与差距定位 |

> 说明：Toutiao 文章是实操速查，不是标准原文；正式对外发文仍应以 GB/T 9704-2012 原文为准。

---

## 二、公文规范：文章要点 vs 当前实现

### 2.1 已对齐

| 规则 | 文章要求 | 当前实现 |
|---|---|---|
| 页边距 | 上 37 / 下 35 / 左 28 / 右 26 mm | ✅ `official.rs` 完全一致 |
| 正文 | 仿宋_GB2312、三号、首行缩进 2 字符 | ✅ `east_asia` / `body_size=32` / `body_indent=640` |
| 标题 | 小标宋、二号、居中 | ✅ `title_size=44`，`heading_east_asia=方正小标宋简体` |
| 纸张/版心 | A4，版心 156×225mm | ✅ 由页边距推导 |
| 层级编号 | 一、→（一）→ 1. →（1），禁止跳级 | ✅ `HeadingNumbering::Official` 已实现 |

### 2.2 调研时未对齐（实施结果见第十节）

| # | 缺口 | 文章要求 | 现状 | 影响 |
|---|---|---|---|---|
| G1 | 标题分级字体 | 一级黑体、二级楷体_GB2312、三/四级仿宋，均三号 | 所有标题共用 `heading_east_asia`（小标宋） | 一眼可辨“不是公文” |
| G2 | 固定行距 | 28 磅 | `fixed_line=580` twips ≈ 29 磅 | 每页 22 行可能偏移 |
| G3 | 版头六要素 | 份号、密级+期限、紧急程度、发文字号（〔〕、完整年份）、签发人、红色分隔线 | 均未生成 | 无法作为正式公文首页 |
| G4 | 主体要素 | 主送机关顶格+全角冒号、附件说明、署名右空 2 字、成文日期、印章位、附注 | 未生成 | 只能当“内部排版稿” |
| G5 | 版记 | 仅偶数页、四号仿宋、上下通栏线、抄送/印发 | 未生成 | 正式发文缺失 |
| G6 | 页码 | `—1—` 一字线、半角宋体四号、单右双左、版心下 7mm | 未生成奇偶页码 | 打印稿不合规 |
| G7 | 附件规范 | 附件首页顶格“附件1”、正文格式与主文一致、页码连续 | 未处理 | 多附件文档不合规 |
| G8 | 字体可用性 | 仿宋_GB2312、方正小标宋 | 未检查本机是否安装 | Word 静默替换，版式走样 |
| G9 | 红头颜色 | 仅发文机关标志可为红色，正文纯黑 | 未设置颜色策略 | 需要人工处理 |

**判断：** 当前 `official` 模板是“公文体版式”，不是“可正式发文的公文生成器”。G1/G2/G8 是低成本高收益；G3–G7 需要新增可选的结构件数据模型。

### 2.3 建议

- **P0（默认不影响现有输出）**：给 `DocMeta` 增加可选的公文结构件字段；仅当显式选择“正式公文”时渲染版头/红线/版记/奇偶页码。默认 `official` 保持现状。
- **P0**：标题按层级设置字体（H1 黑体、H2 楷体_GB2312、H3/H4 仿宋），固定行距改为 28 磅；补字体探测与缺失提示（含安全回退列表）。
- **P1**：附件首页/页码连续、印章占位框（不绘制真实印章）、附注与抄送。
- **验收**：docx XML 断言页边距、四类标题字体、`w:spacing w:line="560"`、奇偶页码字段；用一份“通知/请示/批复”三套 fixture 做黄金测试。

---

## 三、Nature / 学术规范：差距与对齐方案

### 3.1 Nature Formatting Guide 的关键硬约束

- 摘要式 summary paragraph **≤200 词**，四段式：领域入门 2–3 句 → 背景与理由 → 主要结论（“Here we show”）→ 2–3 句意义；面向跨学科读者，尽量不用缩写/数字/测量值。
- 篇幅参考：6 页文章约 2500 词 + 4 个展示项；8 页约 4300 词 + 5–6 个展示项。
- 正文小标题 **≤40 字符**；参考文献正文引用为**上标数字**，不写成方括号（除非会与上标混淆）。
- 参考文献：按出现顺序编号；作者“姓 + 名首字母”；作者超过 5 位只列第一作者 + et al.；期刊名斜体缩写、卷号加粗；数据集/预印本可引用并给 DOI/URL；正文参考文献 guideline 上限 50 条。
- Methods：短粗体小标题分节；**不含图/表**；Methods 追加参考文献从正文末号继续编号。
- 图注：先一句总标题，再逐面板说明；**每条图注 <300 词**；误差棒与统计必须在图注中定义。
- 图尺寸：单栏 90mm、双栏 180mm、页面最大深度 170mm；避免不必要配色与复杂面板。
- Extended Data / Supplementary 有独立的编号与引用规则。

### 3.2 调研时实现对照

| 能力 | 现状 | 差距 |
|---|---|---|
| 论文模板 | `thesis`：封面、原创性声明、章节分节、目录/尾注域、三线表、原生编号 | 面向学位论文，不覆盖 Nature 投稿结构 |
| 参考文献 | 中文 `[1]` 顺序编码 + GB/T 7714 风格 | 无 Nature 上标样式、无 ≤50 条约束、无 DOI/预印本/数据集格式化 |
| 公式 | LaTeX → OMML，`formula_mode=svg` 可注入矢量公式 | ✅ 已达到投稿级 |
| 图表编号/图注 | 有图表题注与编号 | 无 90/180/170mm 约束、无 300 词图注校验、无 Extended Data 结构 |
| 摘要 | 有摘要节 | 无 200 词/四段式校验 |
| 引用管理 | 无 BibTeX/CSL 导入 | 无法与 Zotero/EndNote/期刊样式互通 |
| 样式导入 | 已支持安全导入 `reference.docx`（只取 styles/numbering → StylePack） | 已有基础；缺与引用/图表规范的联动 |
| 结构校验 | 有骨架与占位审计 | 无“悬空引用、字数越界、缩写未定义”检查 |

### 3.3 调整后的方案（按决策 2、3）

- **默认策略 `citation_style=auto`**：
  - `doc_kind=article`、`experiment-report`、`template=thesis/nature-article` → 启用学术 profile；
  - `official`、`business`、`manual`、`book` → 保持 GB/T 7714 方括号数字引用；
  - 显式传 `citation_style=gb7714|nature|none` 时一律以显式值为准。
- **P0：CSL-JSON 引用数据模型 + 两套内置渲染**：Nature 上标数字（作者截断、期刊斜体、卷号加粗）、GB/T 7714 顺序编码；摘要 200 词软校验、Methods 小节、图注 ≤300 词、图宽 90/180/170mm、参考 ≤50 条提示。
- **P0 边界**：学术 profile 只影响引用/结构/图表规范，**不强制英文、不改中文字体**，避免误伤中文实验报告。
- **P1**：BibTeX/DOI 导入；完整 `.csl` 样式引擎（需评估依赖体积与导出性能，暂不进入 P0）。
- **验收**：Nature fixture 断言摘要词数、上标引用 XML、图注长度、作者截断；GB/T 7714 fixture 断言方括号编号；`auto` 在 official 与 article 两种输入下分别命中正确样式。

---

## 四、GitHub / 开源项目的可借鉴点

| 项目/生态 | 可借鉴能力 | 对本案的用法 |
|---|---|---|
| **Quarto**（Manuscripts） | Markdown 稿件、交叉引用、引用、`reference.docx` 样式继承、多格式输出 | 项目已有 `reference.docx` 安全导入；可补 crossref 与 CSL 引用 |
| **Pandoc + pandoc-crossref** | 图表/公式自动编号与交叉引用、引用样式切换 | 借鉴编号/交叉引用模型，避免自研重复 |
| **CSL Styles** | 期刊引用样式库（含 Nature 类样式）、CSL-JSON | 作为引用样式的数据源，替代手写格式化 |
| **Manubot** | DOI/PubMed 元数据抓取、Pandoc 稿件流水线、开放协作 | 借鉴“引用元数据自动补全”，减少模型编造参考文献 |
| **python-docx / docxtpl** | 基于 Word 模板填充结构化内容 | 借鉴“模板 + 数据”生成，适合公文红头/版记这类固定结构 |
| **charts-rs（项目已依赖）** | 服务端光栅化柱/线/饼/散点/热力图 | 直接复用到 DOCX 图表块，无需新增运行时 |
| **ECharts（项目已用）** | SVG 图表、主题化 | PDF/DOCX 导出前预渲染成 SVG/PNG |

> 结论：不需要引入新的重型排版引擎；现有 docgen + charts-rs 已具备 80% 基础，缺的是“结构件、引用样式、图表桥接、质量校验”。

---

## 五、彩色图表：调研时现状与补齐路径

| 输出 | 现状 | 缺口 | 方案（导出时计算） |
|---|---|---|---|
| 聊天 | Mermaid / ECharts(SVG) / KaTeX / 代码高亮，颜色完整 | — | 保持 |
| PPTX | 原生图表（bar/line/pie/scatter/heatmap）或 `chart_style=raster`；9 套主题配色 | — | 保持 |
| DOCX | 仅能嵌入已有图片；Markdown 中 Mermaid/ECharts 代码块不会转图 | **无图表桥接** | 增加 `chart` / `echarts` 围栏 → charts-rs PNG → 按图注/编号插入；复用现有 20MB、14.7×18cm 限制 |
| PDF | 打印对话框 + 简化 Markdown→HTML | Mermaid/ECharts 不进 PDF | 打印前把图块渲染为 SVG 注入打印层；或统一走 DOCX 管线 |
| XLSX | 多工作表导出 | 无原生图表 | 可后置；优先保证数据正确 |
| 独立图件 | `diagram_export`（flowchart/mindmap，png/svg/excalidraw/drawio） | 无通用数据图表导出 | 新增 `chart_export`，产出 PNG/SVG 供文档/邮件/幻灯片复用 |

**性能**：以上均在“导出/打印”时执行，不进入聊天流式热路径；charts-rs 已在依赖中，无新增常驻进程。

---

## 六、会话记忆专项增强（方案已确认并实施）

### 6.1 现状

- 记忆骨架固定 6 节，提炼器按水位线增量更新，阈值约 2 轮/8k tokens；注入预算硬上限 **2000 tokens**。
- 超预算时 `enforceBudget` 从**尾部硬截断**，而正文顺序是“会话摘要 → 关键事实 → 偏好 → 待办 → 文档摘要 → 资料”，因此最容易被砍掉的恰恰是待办/资料。
- `hybrid` 策略只取“摘要 + 关键事实 + 待办 + 文档摘要”，**漏掉“用户偏好与约束”**。
- 项目 `shared_context` 每轮实时拼入系统提示，**没有长度上限**。

### 6.2 建议（不改预算、不加调用）

1. **按优先级丢弃而非尾部截断**：超预算时先丢“资料 → 文档摘要 → 用户偏好 → 待办”，保留摘要与关键事实；仍超限再硬截断。字符串级操作，无性能影响。
2. **hybrid 纳入“用户偏好与约束”**，避免跨会话丢失写作/开发偏好。
3. **提炼器规则补两条**：合并重复项；被后续对话推翻的结论必须删除或改写，完成待办移除或标记 `[x]`。
4. **项目共享上下文 6000 字符上限**（约 3000 tokens），超出追加“已截断”标记，防止一次粘贴导致每轮成本失控。
5. 后续可选（不在本轮）：按模型窗口自适应预算；记忆 FTS 检索而非全量注入。

**验收**：单测覆盖“资料先丢、待办保留”“未知自定义节先丢”“偏好进入 hybrid”“项目上下文截断标记”；预算仍 ≤2000 tokens。

---

## 七、应用进程开销专项增强（方案 A 已确认并实施）

### 7.1 实测基线（开发构建，空闲 6 秒采样）

| 组成 | 内存 | 空闲 CPU |
|---|---:|---:|
| app 进程 | 56 MB | 0.00s/6s |
| WebView2 | 151 MB | 0 |
| 4 个 cmd 包装进程 | 36 MB | 0 |
| 4 个 npx 父进程 | 390 MB | 0 |
| 4 个 MCP server | 264 MB | 0 |
| **合计** | **约 0.9 GB** | **基本为 0** |

结论：CPU 不失控；内存基线偏高，**约 426MB 来自 npx/cmd 包装层**。

### 7.2 方案 A（推荐）：直接启动 npx 缓存包

- 预置 server 仍保持“应用启动即用”，但启动前在 npm `_npx` 缓存中定位 `node_modules/<pkg>/package.json` 的 `bin`，直接用 `node <bin.js>` 启动。
- 找不到缓存时自动回退现有 `npx -y`，功能不变；仅作用于预置 npx server。
- 预期：省掉 4 个 npx + 4 个 cmd 父进程，空闲内存 **约 0.9GB → 0.47GB**；启动略快。
- 风险：缓存版本被固定；缓解为选择最新缓存、缺失即回退、日志记录实际版本。

### 7.3 方案 B（可选）：MCP 懒启动

- 首次使用工具/打开检查器 MCP 页时再启动预置 server；空闲内存可降到约 250MB。
- 代价：工具清单在启动前不可见，或首轮请求多 1–2 秒；需要产品层面确认。

**已决策**：先做方案 A（无感、可回退）；方案 B 仅作为后续可选设置，不作为本批实施内容。

### 7.4 实施后 Windows 复测（2026-12-03）

首次重启发现 4 个服务仍走 npx：现有 v5 配置没有 `is_preset` 字段，反序列化后被当成自定义服务。已增加 v6 迁移，只为命令和参数仍与内置项一致的同名服务恢复标记；随后日志确认 4 个服务全部缓存直启并完成握手，cmd/npx 包装进程均为 0。

干净测试数据目录为 `D:\MyProject\Datas\myagent-docgen-perf-20261203`，仅在该测试副本打开工具总开关，未改动真实会话数据。4 个 MCP 就绪后空闲 6 秒采样：

| 场景与统计口径 | app | WebView2 | cmd | npx | 4 个 MCP | conhost | 合计 | CPU |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 干净实例，原表同口径（仅 WebView 主进程，不计其子进程/conhost） | 47.8MB | 143.7MB | 0 | 0 | 249.6MB | 未计入 | **441.1MB** | 0/6s |
| 干净实例，完整进程树（8 个 WebView、4 个 conhost） | 47.8MB | 604.0MB | 0 | 0 | 249.6MB | 29.6MB | **931.0MB** | 0/6s |
| 恢复真实会话，完整进程树 | 53.7MB | 738.6MB | 0 | 0 | 251.9MB | 29.6MB | **1073.8MB** | 0/6s |

结论：按原报告同口径，空闲内存由约 **0.9GB 降至 441.1MB**，达到约 470MB 目标。完整进程树是本轮新增的更保守口径，不能与旧表直接相减；它显示后续主要优化对象已是 WebView 页面/子进程，而不是 MCP 包装层。

修复前后恢复会话的两次采样中，MCP 启动链（cmd + npx + conhost + server）由 **746.4MB → 281.5MB**，减少 **464.9MB**；8 个 cmd 与 4 个 npx 全部消失，4 个 server 数量及启动时机不变。独立测试实例已在采样后关闭。

---

## 八、决策记录与调整后的实施计划

### 8.1 已确认决策（2026-12-03）

| # | 决策 | 落地口径 |
|---|---|---|
| 1 | 公文结构件**默认关闭** | 仅 `official_strict=true` 或显式选择“正式公文”时渲染版头/红线/版记/奇偶页码；默认 `official` 维持现有版式 |
| 2 | 严谨文章**默认启用**学术规范 | `doc_kind=article` / `experiment-report`（或 `nature-article` 模板）默认走学术 profile；显式 `citation_style` 可覆盖 |
| 3 | **CSL/上标按推荐全量落地** | CSL-JSON 数据模型 + Nature 上标 / GB/T 7714 两套渲染的**全部规则**一次实现；完整 `.csl` 引擎与 BibTeX/DOI 导入作为 P1 首批，不再拆分渲染能力 |
| 4 | 记忆增强按第六节落地 | 优先级丢节、hybrid 纳入偏好、提炼规则、项目上下文 6000 字符上限 |
| 5 | 进程开销走**方案 A** | npx 缓存直启 + 缺失自动回退；不做懒启动 |
| 6 | 全量实施已批准并执行 | 三次审阅后按 8.3 的六批计划全量展开，复用现有模块、工具注册、权限与导出链路 |

### 8.2 学术 profile 的启用判定（避免误伤中文文档）

- **触发**：显式 `doc_kind=article|experiment-report`；或 `template=nature-article`；或 `strict_academic=true`。
- **不触发**：`official`、`business`、`manual`、`book`，以及未声明类型的普通 Markdown 导出。
- **覆盖优先级**：`citation_style=none|gb7714|nature` > `doc_kind` 推断 > 全局默认。
- **作用范围**：仅引用样式、摘要/Methods 结构校验、图注与图宽提示；**不强制英文、不改变中文字体与公文体版式**。

### 8.3 分批实施顺序（六批均已执行，结果见第十节）

**批次 1（已完成）：记忆 + 进程方案 A**

- 记忆：`src/lib/memoryInject.ts`（超预算按节优先级丢弃、hybrid 纳入偏好）、`src/lib/memoryInject.test.ts`、`src-tauri/src/commands/memory/summarize.rs`（去重/结论更新规则）、`src-tauri/src/db/projects.rs`（共享上下文 6000 字符上限）+ 单测。
- 进程：新增 `src-tauri/src/mcp/launcher.rs`（从 npm `_npx` 缓存解析 `package.json#bin`，用 `node` 直启；缺失回退 `npx`）、接入 `mcp/runtime/handshake.rs`、单测覆盖作用域包/版本后缀/回退。
- 验收：针对性 vitest + `cargo test`；重启后实测空闲内存从约 0.9GB 降至约 0.47GB；功能与工具清单不变。

**批次 2：公文字体与行距（G1/G2/G8）**

- `docgen/style.rs` 支持按标题层级设置字体（H1 黑体、H2 楷体_GB2312、H3/H4 仿宋）；固定行距 580→560 twips（28 磅）。
- `docgen/templates/official.rs` 增加字体可用性探测与降级提示（仿宋_GB2312、方正小标宋）。
- 验收：docx XML 断言四类标题字体与 `w:line="560"`；缺字体时导出仍成功并带警告。

**批次 3：学术 profile + CSL/上标**

- 引用数据模型（CSL-JSON 子集）+ 两套渲染（Nature 上标、GB/T 7714）；`auto` 按 8.2 判定。
- 摘要 200 词软校验、Methods 小节、图注 ≤300 词、图宽 90/180/170mm、参考 ≤50 条提示。
- 完整 `.csl` 引擎、BibTeX/DOI 导入放 P1。
- 验收：article 与 official 两份 fixture 分别命中正确引用样式；不改变中文字体。

**批次 4：公文结构件（默认关闭）**

- `DocMeta` 增加可选字段：份号、密级/期限、紧急程度、发文字号、签发人、主送机关、附件说明、署名、成文日期、附注、抄送、印发机关/日期。
- 渲染版头红线、版记（偶数页）、奇偶页码（`—1—`，单右双左）；`official_strict` 才启用。
- 验收：通知/请示/批复三套 fixture；默认 `official` 输出与当前逐字节一致（防回归）。

**批次 5：图表与交付（P1）**

- DOCX ```chart/echarts``` → charts-rs PNG；PDF 打印前预渲染 SVG；新增 `chart_export`。
- 质量校验器（悬空引用、字数越界、术语不一致）放 P2。

### 8.4 性能与回归边界

- 文档相关改动全部在**导出/打印时**执行，不进入聊天流式热路径。
- 记忆改动只是注入前的字符串处理，预算仍为 2000 tokens。
- 进程方案 A 只减少包装进程，不改变 MCP 工具与启动时机。
- 回归门槛：`cargo test`（docgen/launcher/projects）+ 全量 vitest + 重启实测内存。

---

## 九、审阅与最终执行记录

**已确认**

1. 学术 profile 触发口径（8.2）认可。
2. CSL/上标按推荐**全量落地**。
3. 三次审阅后，用户明确要求按本计划全量展开改进，并遵从项目现有结构、避免重复造轮子；六批均按此指令执行。

**最终边界**

- “全量落地”包括 CSL-JSON、Nature 上标、GB/T 7714 两套渲染，以及 P1 首批 BibTeX/DOI 导入；未引入完整 `.csl` / citeproc 引擎。
- 进程优化只实施方案 A；MCP 懒启动仍属后续可选项，不改变当前启动时机。
- 附件首页、印章占位、P2 质量校验器与 XLSX 原生图表不在本轮交付中。

**当前状态**：六批代码实施完成；自动回归与 Windows 实机采样结果见第十节。

---

## 十、实施与验证结果（2026-12-03）

### 10.1 六批交付结果

| 批次 | 已落地内容 |
|---|---|
| 1 | 记忆按优先级丢节、hybrid 纳入偏好、提炼去重/结论更新、项目上下文 6000 字符截断；预置 npx 服务缓存直启及回退。实机发现 v5 旧配置缺少 `is_preset` 导致回退后，补 v6 精确迁移与自定义服务边界测试。 |
| 2 | 公文 H1 黑体、H2 楷体、H3/H4 仿宋；固定行距 560 twips（28 磅）；本机字体缺失仅提示，不阻断导出。 |
| 3 | `article` / `experiment-report` / `nature-article` 学术 profile；CSL-JSON、Nature 真实上标与 GB/T 7714 顺序编码；摘要、Methods、图注、图宽和文献数量质量提示；不改中文字体。 |
| 4 | `official_strict=true` 启用版头、红线、主送、附件、落款、附注、偶数页版记与奇偶页码；默认 `official` 保持原输出。 |
| 5 | DOCX `chart` / 常用 `echarts` option → charts-rs PNG；PDF 打印前 Mermaid/ECharts → SVG；新增受现有审批/路径守卫约束的 `chart_export`；BibTeX 本地导入和 DOI/Crossref 元数据展开。 |
| 6 | 完成全量自动回归、生产构建/包体检查、Tauri 重启采样与本报告状态回写；拆分超体积测试/schema 模块，未放宽任何守卫。 |

### 10.2 最终自动验证

- `cargo test --lib`：**927 项通过，0 失败**。其中包含通知/请示/批复 OPC/XML fixture、默认 `official` 逐字节兼容、CSL/上标、图表 PNG、BibTeX/DOI 转换、launcher 与 v5→v6 配置迁移。
- 全量 Vitest：**106 个测试文件、738 项通过，0 失败**；包含真实 ECharts SSR SVG、PDF 图块预渲染、源码体积和系统提示词预算守卫。
- `tsc --noEmit` 与生产 `tsc -b && vite build`：均通过。
- 包体预算：JS gzip **2565.1 / 2600 KiB**，CSS gzip **48.1 / 60 KiB**，最大单 chunk **443.1 / 520 KiB**，全部在预算内。
- 本轮触及的 Rust 文件 `rustfmt --check` 及相关文件 `git diff --check` 通过；未为格式化而改动无关模块。

### 10.3 实机结果与剩余边界

- 进程实测见 7.4：**缓存直启与消除 cmd/npx 包装层已验证**；原表同口径为 441.1MB，完整进程树与恢复会话口径分别记录，避免把 WebView 页面开销混作 MCP 回退。
- DOCX 结构由真实 ZIP/OPC/XML 集成测试验证；PDF 由真实 SSR SVG 与打印 HTML 测试验证。尚未进行人工 Word/WPS 分页、字体替换和系统打印对话框视觉复核。
- DOI 的解析、合并与 Crossref 响应转换已测试；外部 Crossref 服务实时可达性不属于离线自动回归结论。
- 未引入完整 `.csl` / citeproc、重型排版引擎或新的常驻进程；MCP 启动时机、聊天流式热路径和普通模板默认行为均未改变。

---

## 十一、参考来源

- [公文排版速查版（GB/T 9704-2012）](https://www.toutiao.com/article/7642627783084098088/)（用户提供）
- [Nature — Formatting guide](https://www.nature.com/nature/for-authors/formatting-guide)
- [Quarto — Authoring Manuscripts](https://quarto.org/docs/manuscripts/authoring/rstudio.html)
- [Quarto Extensions（学术稿件模板）](https://quarto.org/docs/extensions/listing-formats)
- [Pandoc](https://pandoc.org/)
- [pandoc-crossref](https://github.com/lierdakil/pandoc-crossref)
- [Citation Style Language Styles](https://github.com/citation-style-language/styles)
- [Manubot](https://manubot.org/)（Manuscripts, open and automated）
- [python-docx](https://github.com/python-openxml/python-docx)
- [docxtpl](https://github.com/elapouya/python-docx-template)
