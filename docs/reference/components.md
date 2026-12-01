# 参考：组件清单

> 归属：参考 | 负责人：@Sycamorelost | 复审日期：2027-05-31 | 由 `node scripts/list-components.mjs` 生成

本文件是**索引**，不是 API 手册：列出组件的导出名、所在文件与一句话职责。props 以源码类型标注为准。
改动组件后重新执行生成脚本，避免手写清单过期。

共 66 个组件。

| 目录 | 组件 | 文件 | 职责 |
|---|---|---|---|
| . | `AssistantTimeline` | [AssistantTimeline.tsx](../../src/components/AssistantTimeline.tsx) | 流式与历史共用的 assistant 时间线;所有片段均为消息列的直接子块。 |
| . | `BudgetRing` | [BudgetRing.tsx](../../src/components/BudgetRing.tsx) | 头部预算用量环(方案 4.4/5.2):两种模式下常显上下文预算占比,永不隐藏。 |
| . | `CodeBlock` | [MemoMarkdown.tsx](../../src/components/MemoMarkdown.tsx) | 代码块容器:语言标签 + 行数 + 展开/收起 + 复制。长代码默认折叠。 |
| . | `ConfirmDialog` | [ConfirmDialog.tsx](../../src/components/ConfirmDialog.tsx) | 应用内确认对话框 —— 替代 window.confirm(Tauri/WebView 环境下原生确认框的 |
| . | `ContextMenu` | [ContextMenu.tsx](../../src/components/ContextMenu.tsx) | 边界保护 + 偏移定位(仅顶级菜单) |
| . | `DataDirSetupDialog` | [DataDirSetupDialog.tsx](../../src/components/DataDirSetupDialog.tsx) | 首次启动引导:选择数据存储位置。 |
| . | `EchartsBlock` | [EchartsBlock.tsx](../../src/components/EchartsBlock.tsx) | 容错解析 option:直接 JSON.parse 失败后,剥离注释/尾逗号/option= 前缀再试一次。 |
| . | `estimateReasoningTokens` | [ReasoningBlock.tsx](../../src/components/ReasoningBlock.tsx) | 思考 token 估算:CJK 约 1 字/token,ASCII 约 4 字符/token(仅用于无端点上报时的「约 N」展示)。 |
| . | `LongTermMemoryPanel` | [LongTermMemoryPanel.tsx](../../src/components/LongTermMemoryPanel.tsx) | 长期记忆(知识图谱)面板容器:负责数据加载 / 清除与子卡片编排。 |
| . | `McpApprovalDialog` | [McpApprovalDialog.tsx](../../src/components/McpApprovalDialog.tsx) | HITL 审批对话框:监听 `mcp-approval-request` 事件,4 种决策按钮。 |
| . | `MemoryDiffDialog` | [MemoryDiffDialog.tsx](../../src/components/MemoryDiffDialog.tsx) | 记忆版本 diff 并排视图(迭代 D3.3):行级 LCS diff,左旧右新双栏,可滚动。 |
| . | `MemoryHandoffDialog` | [MemoryHandoffDialog.tsx](../../src/components/MemoryHandoffDialog.tsx) | 切换模型交接弹窗(迭代 D3.1):4 种记忆注入策略 + 各策略 token 预估。 |
| . | `MemPanel` | [MemPanel.tsx](../../src/components/MemPanel.tsx) | — |
| . | `MermaidBlock` | [MermaidBlock.tsx](../../src/components/MermaidBlock.tsx) | Mermaid v12 图表渲染器(DOM-first): |
| . | `ModelSwitchDialog` | [ModelSwitchDialog.tsx](../../src/components/ModelSwitchDialog.tsx) | — |
| . | `OnboardingDialog` | [OnboardingDialog.tsx](../../src/components/OnboardingDialog.tsx) | 首次安装向导。 |
| . | `OutlinePanel` | [OutlinePanel.tsx](../../src/components/OutlinePanel.tsx) | 会话纲要:右缘贴边短横线(每条 = 一次回答),hover 展开完整纲要浮层。 |
| . | `PromptDialog` | [PromptDialog.tsx](../../src/components/PromptDialog.tsx) | 应用内文本输入对话框 —— 替代原生 window.prompt |
| . | `ResizeHandle` | [ResizeHandle.tsx](../../src/components/ResizeHandle.tsx) | 侧栏宽度拖拽把手:悬停/拖拽时高亮品牌色。 |
| . | `StreamingBubble` | [StreamingBubble.tsx](../../src/components/StreamingBubble.tsx) | 流式气泡:独立订阅 streaming[sessionId],ChatPage 主树不随 50ms 去抖重渲染。 |
| . | `SubagentCard` | [SubagentCard.tsx](../../src/components/SubagentCard.tsx) | 时间线中的子代理块:默认单行,展开查看动作、过程、回执或持久化结果。 |
| . | `Titlebar` | [Titlebar.tsx](../../src/components/Titlebar.tsx) | 自定义标题栏(简洁模式): |
| . | `Toast` | [Toast.tsx](../../src/components/Toast.tsx) | 通用轻提示组件:沿用既有 .toast 视觉(底部居中深色胶囊)。 |
| . | `ToolActivityBar` | [ToolActivityBar.tsx](../../src/components/ToolActivityBar.tsx) | 工具执行活动条:工具名 + 参数摘要 + 实时输出最后一行 + 已耗时。 |
| . | `ToolTraceGroup` | [ToolTrace.tsx](../../src/components/ToolTrace.tsx) | 连续工具调用组(≥2 条):默认折叠为一行汇总,展开后逐条渲染。 |
| . | `TrayMenu` | [TrayMenu.tsx](../../src/components/TrayMenu.tsx) | 托盘右键菜单(独立无边框透明窗口)。 |
| . | `TutorialCard` | [TutorialCard.tsx](../../src/components/TutorialCard.tsx) | 单张教程卡:默认折叠,展开后渲染 markdown,代码块带复制按钮。 |
| . | `uiConfirm` | [confirmService.tsx](../../src/components/confirmService.tsx) | 弹应用内确认框,用户点「确认」→ true,「取消」/遮罩/Esc → false。 |
| agent | `AgentPickerDialog` | [AgentPickerDialog.tsx](../../src/components/agent/AgentPickerDialog.tsx) | 使用习惯排序:高频智能体在所属分类内前置;未列出者回落内置顺序(排序稳定)。 |
| agent | `emptyEditor` | [AgentCard.tsx](../../src/components/agent/AgentCard.tsx) | 完整智能体表单状态(新建与编辑共用)。 |
| bubble | `AttachmentCards` | [AttachmentCards.tsx](../../src/components/bubble/AttachmentCards.tsx) | 附件卡列表(渲染在气泡上方)。 |
| bubble | `OutputCards` | [OutputCards.tsx](../../src/components/bubble/OutputCards.tsx) | 会话产物卡片(M2): |
| bubble | `SourceCards` | [SourceCards.tsx](../../src/components/bubble/SourceCards.tsx) | 联网来源卡片列表(渲染在气泡下方)。默认折叠、小字号:来源是辅助信息,不占主体版面。 |
| composer | `AttachmentCenterPicker` | [AttachmentCenterPicker.tsx](../../src/components/composer/AttachmentCenterPicker.tsx) | 附件中心选择器:勾选 → 确认 → 导入到当前会话(已解析的复用 doc_chunks)。 |
| composer | `AttachmentPreviewPane` | [AttachmentPreviewPane.tsx](../../src/components/composer/AttachmentPreviewPane.tsx) | 附件中心导入选择器的右侧预览栏。 |
| composer | `AttachTray` | [AttachTray.tsx](../../src/components/composer/AttachTray.tsx) | 待发送附件 chip 列表(图标 / 名称 / 大小 / 移除)。 |
| composer | `Composer` | [Composer.tsx](../../src/components/composer/Composer.tsx) | — |
| composer | `findAtTrigger` | [AtMenu.tsx](../../src/components/composer/AtMenu.tsx) | F9:光标前活跃的 @ 触发词(@ 须在行首/空白后,其后 ≥1 个非空白字符)。 |
| composer | `QuoteTray` | [QuoteTray.tsx](../../src/components/composer/QuoteTray.tsx) | 待发送引用条:引用 · 角色 · 时间 · 字数 + 单行摘要(完整原文留在 state)。 |
| composer | `ToolBar` | [ToolBar.tsx](../../src/components/composer/ToolBar.tsx) | 输入框底部工具条:附件 / 联网 / 思考强度 / 自定义 chip / 发送或停止。 |
| icons | `I` | [base.tsx](../../src/components/icons/base.tsx) | 共享线性 SVG 图标库。 |
| inspector | `ArtifactsTab` | [ArtifactsTab.tsx](../../src/components/inspector/ArtifactsTab.tsx) | 产物页签(P6 / D14):会话附件 + 工具写出的工作区文件。 |
| inspector | `ChangesTab` | [ChangesTab.tsx](../../src/components/inspector/ChangesTab.tsx) | 变更与回滚页签(P6 / 对标设计稿):当前快照卡 + 文件变更列表 + Diff 卡 + 回滚粒度双卡。 |
| inspector | `ContextTab` | [ContextTab.tsx](../../src/components/inspector/ContextTab.tsx) | 上下文与记忆页签(P6 / 设计稿):大%用量卡(图例+统计)+ 一键压缩 + memory.md 摘要卡 |
| inspector | `Inspector` | [Inspector.tsx](../../src/components/inspector/Inspector.tsx) | 右栏检查器(简化版):只保留工具流水,其他页签(产物/变更/上下文)已删除。 |
| inspector | `ToolStreamTab` | [ToolStreamTab.tsx](../../src/components/inspector/ToolStreamTab.tsx) | 工具流水页签(P6 / 设计稿):统计卡 + 筛选 chips(带计数)+ 时间线 + 失败重试/跳过 |
| longterm | `EntityDetailsCard` | [EntityDetailsCard.tsx](../../src/components/longterm/EntityDetailsCard.tsx) | 实体明细卡:搜索 + 可展开观测与关系。 |
| longterm | `LongTermSummaryCard` | [SummaryCard.tsx](../../src/components/longterm/SummaryCard.tsx) | 长期记忆概览卡:数据源路径 / 四项统计 / 刷新与清除。 |
| longterm | `RelationGraphCard` | [RelationGraphCard.tsx](../../src/components/longterm/RelationGraphCard.tsx) | 关系网络卡:零依赖 SVG 圆环布局。 |
| longterm | `TypeDistributionCard` | [TypeDistributionCard.tsx](../../src/components/longterm/TypeDistributionCard.tsx) | 类型分布卡:按 entityType 聚合的横向条形图。 |
| mem | `MemConflictBar` | [MemConflictBar.tsx](../../src/components/mem/MemConflictBar.tsx) | 记忆编辑冲突提示条:外部变更时的「查看 / 丢弃」。 |
| mem | `MemConflictDialog` | [MemConflictDialog.tsx](../../src/components/mem/MemConflictDialog.tsx) | 记忆编辑冲突:展示磁盘最新版本,可继续编辑或采用新版本。 |
| mem | `VersionHistory` | [VersionHistory.tsx](../../src/components/mem/VersionHistory.tsx) | 记忆历史版本列表(勾选两条并排对比 / 与当前对比 / 回滚)。 |
| search | `buildSearchItems` | [SearchResultList.tsx](../../src/components/search/SearchResultList.tsx) | 后端结果拍平为可导航列表,顺序即分组展示顺序 |
| search | `SearchPalette` | [SearchPalette.tsx](../../src/components/search/SearchPalette.tsx) | P16:弹出式搜索面板(从 Sidebar 拆出,控制单文件体积)。 |
| sidebar | `NavRail` | [NavRail.tsx](../../src/components/sidebar/NavRail.tsx) | 侧栏导航区:折叠时整个侧栏不渲染。 |
| sidebar | `ProjectListView` | [ProjectList.tsx](../../src/components/sidebar/ProjectList.tsx) | 项目区块:每个项目绑定一个本地工作文件夹,项目与其会话均可折叠。 |
| sidebar | `SectionFlatList` | [SectionFlatList.tsx](../../src/components/sidebar/SectionFlatList.tsx) | 侧栏「记忆库 / 知识库」分区的扁平列表(分区头 + 标题/时间行), |
| sidebar | `SessionRowItem` | [SessionRow.tsx](../../src/components/sidebar/SessionRow.tsx) | Sidebar 单行会话项(含内联重命名 + 多选勾选框) |
| sidebar | `Sidebar` | [Sidebar.tsx](../../src/components/sidebar/Sidebar.tsx) | Sidebar 主容器(DeepSeek 风格): |
| sidebar | `SidebarBatchBar` | [SidebarBatchBar.tsx](../../src/components/sidebar/SidebarBatchBar.tsx) | 多选模式顶部的批量操作栏。 |
| sidebar | `SidebarHeader` | [SidebarSections.tsx](../../src/components/sidebar/SidebarSections.tsx) | 顶部固定区:新对话按钮,全宽胶囊 + 贴顶部 + 右侧与会话区同高 |
| sidebar | `SidebarMenus` | [Menus.tsx](../../src/components/sidebar/Menus.tsx) | Sidebar 的所有浮层菜单 + 确认弹窗 |
| sidebar | `SidebarOverlays` | [SidebarOverlays.tsx](../../src/components/sidebar/SidebarOverlays.tsx) | 底部浮层:右键菜单/确认弹窗 + Toast + 搜索面板(Portal 到 body) |
| sidebar | `SidebarResize` | [SidebarResize.tsx](../../src/components/sidebar/SidebarResize.tsx) | 右侧拖拽调宽手柄:拖拽中临时关闭抽屉宽度过渡(保证跟手),双击复位默认宽度。 |
| sidebar | `TimeListView` | [TimeList.tsx](../../src/components/sidebar/TimeList.tsx) | P0:扁平列表,去掉「今天/昨天/7 天内」等时间分组 —— 用户要求删除分组,直接按更新时间倒序 |
