# 美赛 O 奖论文章节骨架与行文句式

> 来源：2025 MCM/ICM C 题（2501869、2507817）+ A 题（2511565、2504218）O 奖论文。
> 用途：math-modeler 写作阶段组织章节、套用行文句式时检索。

## 统一章节骨架（6 篇 O 奖高度一致）

```
Summary Sheet（独立一页，含 Keywords）
1 Introduction
  1.1 Background（用真实数据切入，如"2024 巴黎美中各 40 金"）
  1.2 Restatement of the Problem（拆成 Task 1/2/3，逐条列交付物）
  1.3 Literature Overview（按方法演进综述，指出前人缺口）
  1.4 Our Work（图1：技术路线流程图）
2 Assumptions and Justification（每条假设配理由，编号列出）
3 Notations（表格：符号 / 含义 / 单位）
4 Data Processing
  4.1 Data Cleaning（空值/命名统一/异常值规则）
  4.2 Data Overview（箱线图/偏态分析/描述统计）
5 Task 1 ...（每个 Task 独立一章：建模→求解→验证）
6 Task 2 ...
7 Task 3 ...
8 Sensitivity Analysis / Error Analysis
9 Evaluation of Model
  9.1 Strengths
  9.2 Weakness
References（APA 格式，≥10 条真实文献）
```

## 文献综述句式（2501869 原文）

> "Initially, many researchers relied on ordinary least squares (OLS) regressions due to their ease of interpretation. However, a significant challenge in predicting Olympic medals is accurately reflecting the substantial number of nations that have yet to achieve any medals."
>
> "Afterwards, machine learning techniques (e.g. Random forest and XGboost) have gained traction... However, random forests and XGBoost... lack the ability to explicitly model truncation and zero-inflated data, leading to prediction bias."

**模板**：`Initially, [旧方法]. However, [缺口]. Afterwards, [新方法]. However, [仍有缺口]. Given that [本文数据特征], [本文方法].`

## 强弱评价句式（2501869 原文）

> Strength: "When explaining the great coaching effect, the use of 2SLS eliminates endogeneity between variables."
>
> Weakness: "Due to the limitations of the subject, the model does not introduce the influence of factors such as economics and humanities, which may lead to errors."

## 数据分布诊断 → 模型匹配对照（O 奖核心思维）

| 数据特征 | 诊断信号 | 匹配模型 | 对比基准 |
|---|---|---|---|
| 零膨胀（大量 0） | 零值占比 >30% | Hurdle / Zero-inflated Poisson | vs OLS / Poisson |
| 右删失（上限封顶） | 最大值扎堆 | Tobit | vs OLS |
| 二分类因变量 | 是/否 | Logistic / Probit | vs 线性概率 |
| 计数因变量 | 离散非负 | Poisson / Negative Binomial | vs OLS |
| 时序预测 | 时间趋势+季节 | ARIMA / 灰色预测 | vs 朴素均值 |
| 变量选择 | 特征多 | Lasso / Ridge | vs OLS |
| 因果推断 | 有内生性 | 2SLS / 双重差分 | vs OLS |
| 空间分布 | 地理坐标 | 反距离 / 克里金 | vs 全局回归 |
| 多指标排序 | 综合评价 | AHP / TOPSIS / 熵权 | vs 等权 |
| 物理连续过程 | 守恒/增长机制 | 微分方程 / 磨损模型 | vs 经验拟合 |

## 行文规则

- 全文英文，被动语态为主（"is employed / is constructed / are excluded"）。
- 每个结论句后给定量证据（数字、图表编号、结果文件）。
- 图1=技术路线流程图，图2=数据概览图；坐标轴含单位。
- 公式连续编号并在正文引用；删除内容后重编号。
- 区分"已验证结果 / 模型推断 / 未核验文献"。
