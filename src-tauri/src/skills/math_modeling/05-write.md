# 阶段 5：写作

目标：先产英文 Summary Sheet，再按所选模板成文，读者能顺着「诊断 → 模型 → 结果 → 检验」复核每个数字。

## 第 0 步：先生成 Summary Sheet（导出前必填，阻断检查）
- 独立一页，按 Task 分段，每段固定句式：`In Question/Task N, this paper proposes/employs [方法] to address [数据特征]. [机制]. [定量结果].`
- 每段必含定量结果（具体数字/概率/增量）；结尾 Keywords 5 个方法词。
- 词数 250–450；缺赛题号、摘要或关键词时阻断导出。
- 范例检索 `agents_prompts/references/outstanding-summary-example.md`。

## outstanding 模板（英文 O 奖骨架，MCM/ICM 默认）
1. Summary Sheet（独立一页）。
2. Introduction：1.1 Background（真实数据切入）/ 1.2 Restatement（拆 Task）/ 1.3 Literature Overview / 1.4 Our Work（图1 流程图）。
3. Assumptions and Justification：逐条编号，每条写依据与可检验方式。
4. Notations：表格给符号、含义、单位、取值范围。
5. Data Processing：4.1 清洗规则 / 4.2 概览（箱线图+偏态）。
6. 按 Task 分章：每章建模→求解→验证；跨 Task 变量传递显式说明。
7. Sensitivity Analysis / Error Analysis：参数扰动或情景对比。
8. Evaluation：9.1 Strengths / 9.2 Weakness（Weakness 具体到未引入因素）。
9. References：APA 格式，≥10 条真实文献。

## 文献综述句式（从 O 奖归纳）
`Initially, [旧方法]. However, [缺口]. Afterwards, [新方法]. However, [仍有缺口]. Given that [本文数据特征], [本文方法].`

## chinese_classic 模板（中文九段，兼容旧评测）
1. 问题重述 → 2. 模型假设 → 3. 符号说明 → 4. 模型建立 → 5. 模型求解 → 6. 结果与数值校验 → 7. 敏感性分析 → 8. 模型评价与推广 → 9. 参考文献。

## 通用写作规则
- 每个结论句后给证据：公式编号、图表编号或结果文件路径。
- 数字保留有效数字并与结果 JSON 一致；不把中间过程数当结论。
- 公式、图、表编号在正文引用处与实体处一致；删除内容后重编号。
- 区分「已验证结果 / 模型推断 / 未核验文献」，不混写。

## 导出
- DOCX 用 doc_generate，保持所选模板小节标题：中文传 `doc_kind=modeling`，英文传 `doc_kind=modeling_outstanding`。
- 引用英文用 APA、中文用 GB/T 7714，不混排；导出后回读检查小节、编号与图表数量。
