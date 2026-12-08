# 阶段 1：系统综述协议与 PRISMA 流程

目标：在检索前把综述问题钉死，保证检索可复现、筛选无遗漏，符合 PRISMA 2020。

## 综述协议（protocol.md）
动笔检索前先写协议，含以下字段，缺项不进入检索：
- 研究问题：PICO（Population 人群 / Intervention 干预 / Comparison 对照 / Outcome 结局）。
- 纳入标准：研究类型、发表年份、语言、样本量下限。
- 排除标准：综述/信件/重复发表/数据不可用。
- 检索式：每个数据库一套，含 MeSH 词与自由词，布尔逻辑完整，记录检索日期。
- 数据库清单：至少两个（如 PubMed / Embase / Cochrane / arXiv），注明覆盖范围。
- 筛选流程：去重 → 标题摘要初筛 → 全文复筛，每步双人独立 + 不一致仲裁。
- 数据提取表：预定义字段（作者、年份、样本量、效应量、偏倚风险）。

## PRISMA 流程图字段
检索完成后生成 PRISMA 流程图数据（prisma.json）：
- records_identified（各数据库检出数，含去重前总数）。
- records_after_duplicates_removed（去重后）。
- records_screened（标题摘要初筛数）。
- records_excluded_title_abstract（初筛排除数 + 原因分布）。
- full_texts_assessed（全文复筛数）。
- full_texts_excluded（全文排除数 + 原因）。
- studies_included（最终纳入数）。

## 完成判据
- protocol.md 含 PICO、纳入/排除标准、检索式、筛选流程。
- prisma.json 各字段非负整数，且数量守恒：纳入 = 全文复筛 - 全文排除。
- 检索式记录了数据库与日期，可复现。
