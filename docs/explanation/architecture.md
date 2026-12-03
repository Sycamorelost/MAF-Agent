# 解释：架构说明

> 归属：解释 | 负责人：@Sycamorelost | 复审日期：2027-05-31 | 骨架：arc42 精简 8 节 + C4 上下文/容器两图

本文回答「为什么这样分层、边界在哪」。功能清单见 [README](../../README.md)，命令见[质量命令清单](../reference/quality-commands.md)。

## 1. 目标与约束

| 类型 | 内容 |
|---|---|
| 首要质量目标 | ① 数据不出本机 ② 工具调用可审计、可审批 ③ 长任务可中断可恢复 ④ 单文件可维护 |
| 技术约束 | Tauri 2（复用系统 WebView2，不捆绑 Chromium）；SQLite 单文件库；Windows 为主平台，Linux 只保证可编译 |
| 组织约束 | 单人维护，因此拒绝重型质量平台，选择「少而硬」的自动化门（见 [ADR 0001](../adr/0001-adopt-quality-gates.md)） |
| 明确不做 | 不做模型托管、不做数据中转、不做多租户服务端 |

## 2. 上下文与范围（C4 上下文）

```text
                ┌──────────────────────────────┐
   用户 ───────▶│        myAgent 桌面应用       │
                │  (Tauri 主进程 + 前端 WebView)│
                └───┬────────┬─────────┬───────┘
                    │        │         │
      OpenAI 兼容端点 │  联网搜索后端 │  MCP Server(stdio / HTTP)
      (用户自备 Key) │ (可插拔)     │  (外部进程)
                    ▼        ▼         ▼
                 模型服务   搜索服务    工具提供方
```

外部依赖只有三类，全部由用户在设置中显式配置；应用本身不发起遥测，不访问自有服务器。

## 3. 解决方案策略

1. **重活放 Rust**：附件解析、检索排序、流式转发、密钥链、工具调度、子代理运行器都在 Rust 侧；前端只负责渲染与交互。这样避免大文件与大循环占用 WebView 主线程。
2. **契约集中**：IPC 入口集中在 `src-tauri/src/commands/`，前端只经 `src/lib/ipc/` 调用；两边各有一层类型定义，禁止组件直接拼 `invoke` 字符串。
3. **状态归属单一**：会话与消息落 SQLite；界面态放 Zustand；纯文本记忆放 `memory.md`。同一事实只有一处真源。
4. **安全默认收紧**：CSP 白名单、工作区沙箱、三档审批、密钥加密、迁移前快照。能力都通过 Tauri capabilities 按窗口授予。
5. **失败可恢复**：子代理 worktree 隔离失败自动回滚；上下文压缩写水位线避免重复计费；工具日志按会话滚动保留。

## 4. 构建块视图（C4 容器）

| 构建块 | 位置 | 职责 |
|---|---|---|
| 前端应用 | `src/` | 路由（`pages/`）、组件（`components/`）、状态（`stores/`）、IPC 封装（`lib/ipc/`）、令牌化样式（`styles/`） |
| IPC 命令层 | `src-tauri/src/commands/` | 210 个 `#[tauri::command]` 入口，参数校验与错误映射 |
| Provider 层 | `src-tauri/src/provider/` | 服务商模板、模型卡、Key 轮换、DPAPI/AES-GCM 密钥链、计价 |
| 会话与存储 | `src-tauri/src/db/` | schema 与迁移（`SCHEMA_VERSION`）、消息、分支、用量、索引、压缩快照 |
| MCP / 工具层 | `src-tauri/src/mcp/` | 客户端（stdio / Streamable HTTP）、内置工具、审批与安全策略、命名空间 |
| 子代理运行器 | `src-tauri/src/subagent/` | manager / runner / scheduler / policy / worktree / journal / receipt |
| 检索 | `src-tauri/src/retrieval.rs`、`websearch/`、`doc/` | 3-gram 展开、覆盖率打分、RRF 融合；搜索后端与正文提取；文档切块与索引 |
| 文档生成 | `src-tauri/src/fs/docgen/` | 模板、样式、图表、公式（docx→OMML、PDF→KaTeX） |
| 媒体 | `src-tauri/src/mcp/builtin/media/` | 图片合成/生成、演示文稿（pptx）、图元导出（svg/drawio/Excalidraw） |
| GUI 自动化 | `src-tauri/src/gui/` | UI Automation / SendInput / 窗口枚举，仅 Windows 目标 |

依赖方向：`commands → 领域模块 → db / provider / mcp`。领域模块之间不互相调用命令层；**禁止反向依赖**（db 不依赖 commands）。

## 5. 运行时视图：单轮请求

```text
前端提交(消息+附件+工具定义)
   │  chat_stream
   ▼
读取历史与 memory.md → 裁剪上下文 → token 估算 → 写 session_events
   │
   ▼
请求模型端点 ──SSE──▶ 前端边收边渲染
   │
   ├─ 返回工具调用 → dispatcher 风险评估/审批 → 执行 → 结果作为 tool 消息续接（循环）
   │
   └─ 调用 delegate/spawn_agents → SubagentContext 接管：
        建任务树 → 申请读写并发槽 → 独立 LLM 循环 → 收结构化 receipt
        → 以 maf-tool 围栏 JSON 注入主流，前端渲染为平级子代理卡片
   │
   ▼
落库 messages / usage_record / tool_call_log，同步任务清单与产物登记
```

关键设计：

- **子代理独立消息循环**：`tokio::select!` 同时监听模型流、root cancel、parent cancel、deadline 四支路，任一触发立即返回终态，避免「父任务取消但子任务继续烧 token」。
- **token 不设整树硬上限**：只靠深度 ≤4、并发 ≤256、工具轮次 ≤200、deadline、读写闸门、worktree 隔离控风险。原因是历史硬上限会在复杂项目中把整树误杀。
- **终态锁定**：子代理进入 `completed / failed / cancelled / partial` 后丢弃后续事件，UI 不再更新。
- **上下文压缩**：先截断旧工具结果，再把最早轮次交给模型摘要，尾部保留约 55% 预算；快照写 `session_compactions` 并维持水位线单调推进。

## 6. 部署视图

- 单机单进程：主窗口 + 托盘常驻 + 贴边小窗（独立 WebView 窗口）。
- 数据目录可迁移，默认在应用数据文件夹：`metaagent.db`、`settings.json`、`secrets/`、`conversations/<id>/memory.md`、`notes/`、`attachments/`。
- 打包：NSIS / MSI（Windows），AppImage（Linux 构建产物不承诺可用性）。
- 升级：数据库迁移前 `VACUUM INTO` 快照，保留最近 2 份，异常可手工回滚。

## 7. 横切概念

| 概念 | 落点 | 约束 |
|---|---|---|
| 安全 | `commands/`、`mcp/shell/`、`capabilities/default.json` | 路径组件级边界比较；高危操作逐次审批；CSP 白名单 |
| 审计 | `db/tool_log.rs`、`session_events` | 每次工具调用留痕，密钥脱敏；按会话保留最近 500 条 |
| 错误语义 | 全量 `thiserror` + 前端错误映射 | 用户可见文案说「卡点 + 已试方案 + 下一步」，不暴露内部栈 |
| 提示词分层 | `src/lib/systemPrompt.ts` + `agents_prompts.rs` | 系统层只留物理事实；人格由智能体承载；契约有标记防重复追加 |
| 样式 | `src/styles/_tokens/` | 令牌唯一真源，禁止硬编码（见[设计系统](../reference/ui-design-system.md)） |
| 可访问性 | `src/styles/base.css` 全局焦点与减少动效 | 组件不自造焦点样式；图标按钮必须有 `aria-label` |

## 8. 质量要求与已知风险

| 质量要求 | 证据 |
|---|---|
| 可维护性 | 单文件 ≤400 行 / 24KB，存量基线只降不升（`src/lib/fileSize.test.ts`） |
| 正确性 | Rust 单测 + 前端单测 + 覆盖率阈值 + 核心模块变异测试 |
| 安全性 | 依赖审计阻断、cargo-deny 策略、CSP、审批档位 |
| 可交互性 | 全局焦点环、减少动效、axe 扫描（关键界面） |

| 风险 | 缓解 |
|---|---|
| 跨平台只保证编译，不代表 UI 可用 | CI 只跑 `cargo check`；Linux 问题在文档中标注为「未验证」 |
| 视觉回归基线受字体与 DPI 影响 | 只覆盖关键界面，固定 DPI 与主题，容差参数化 |
| 提示词膨胀拖慢首 token | 契约与协议都有字符数上限测试（`systemPrompt.test.ts`） |
| 单人维护导致文档腐化 | 每篇文档有 owner 与复审日期，CI 检查坏链 |
