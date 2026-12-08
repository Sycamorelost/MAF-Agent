# 阶段 2：证据链与引用核验（I4）

目标：每条结论都能追溯到原文证据，区分「原文事实 / 模型推断 / 未核验」，不编造引用。

## 证据表（evidence.json）
为综述中的每条引用建立证据条目，字段如下：
- citation：作者-年份 或 DOI，必须与 references 表一致。
- location：原文定位（页码 / 段落 / 图表号），找不到则标 null。
- claim：综述中引用该文献支撑的结论原文片段。
- source_type：原文事实 / 模型推断 / 未核验，三选一。
- evidence_quote：原文中支撑该结论的直接引语（短引用，不超过两句）。
- verified：是否已核验（true / false）；未核验必须显式标注，不得默认通过。

## 引用核验规则（逐条执行）
1. 每条引用的作者、年份、DOI 必须与 references.json 完全一致；不一致即报冲突。
2. 综述中出现的每个数字结论（患病率、效应量、p 值、样本量）都必须有对应 evidence.json 条目，且 location 非空。
3. 区分三层：
   - 原文事实：有 direct quote 支撑，location 精确。
   - 模型推断：基于原文的合理外推，必须标注「推断」且给出推理依据，不得冒充原文。
   - 未核验：无法定位原文的，保留 claim 但 source_type = 未核验，提醒用户人工核对。
4. 同一文献不重复引用同一结论；不同结论分别建条目。
5. 引用格式统一（GB/T 7714 或目标期刊格式），导出前由 doc_generate 校验。

## 冲突输出
核验发现的不一致写入 citation_conflicts.json，每条：{citation, field, expected, found, suggestion}。

## 完成判据
- 每条数字结论都有 evidence.json 条目，location 非空或显式标未核验。
- 引用与 references 表无不一致；有冲突则全部写入 citation_conflicts.json。
- 无「凭空出现」的引用：evidence.json 的每条 citation 都能在 references.json 找到。
