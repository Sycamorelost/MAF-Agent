//! 模型模板库正文（S1-7）：每个模板的假设/变量/步骤/起始脚本/检验清单。
//!
//! 脚本只作为文本给模型看，由 `math_run` 在沙箱里跑；这里不放任何执行逻辑。

use super::Template;

pub(crate) const TEMPLATES: [Template; 6] = [
    Template {
        id: "lp",
        name: "线性规划 / 混合整数规划",
        when: "目标与约束都能写成线性式；变量可连续（LP）或有整数要求（MILP）",
        assumptions: &[
            "目标函数与约束均为线性，可加性成立",
            "资源约束的系数在决策周期内稳定",
            "连续松弛后的最优值可作为整数解的下界参考",
        ],
        variables: &[
            "决策变量 x_j ≥ 0（含义、单位、取值范围）",
            "目标系数 c_j（单位/单位决策量）",
            "约束系数 a_ij 与右端项 b_i（单位与一致性）",
        ],
        steps: &[
            "写出目标函数与每条约束，并逐条标注量纲",
            "检查可行域非空（先给一个可行点）",
            "求解并报告目标值与对偶价格",
            "做灵敏度：右端项 ±10% 时最优值的变化",
        ],
        script: r#"import json
import os
from scipy.optimize import linprog

# 最小化 c^T x，A_ub x <= b_ub
c = [3, 5]
A_ub = [[1, 0], [0, 2], [3, 2]]
b_ub = [4, 12, 18]
res = linprog(c, A_ub=A_ub, b_ub=b_ub, bounds=[(0, None)] * 2, method="highs")
out = {
    "status": "ok" if res.success else "failed",
    "objective": None if res.fun is None else float(res.fun),
    "x": [] if res.x is None else [float(v) for v in res.x],
}
path = os.path.join(os.environ["MATH_RUN_OUT_DIR"], "result.json")
with open(path, "w", encoding="utf-8") as f:
    json.dump(out, f, ensure_ascii=False, indent=2)
print(json.dumps(out, ensure_ascii=False))
"#,
        checklist: &[
            "可行域非空且给出一个可行点",
            "目标值与 x 都写过容差断言（math_check numeric）",
            "灵敏度分析至少给出一个参数扰动结果",
        ],
    },
    Template {
        id: "regression",
        name: "回归 / 统计建模",
        when: "需要解释变量对结果的影响，或做预测并给出置信区间",
        assumptions: &[
            "残差零均值、方差齐性、近似正态",
            "自变量之间不存在严重多重共线性",
            "样本量足够（经验值：每个自变量至少 10 个观测）",
        ],
        variables: &[
            "因变量 y 与其单位",
            "自变量 x_i 与其单位",
            "样本量 n、缺失值处理方式",
        ],
        steps: &[
            "先做描述统计与缺失率检查（math_check contract）",
            "拟合模型并报告系数、标准误、R²",
            "做残差诊断：正态性/方差齐性（math_check stat）",
            "给出效应量与置信区间，不只报 p 值",
        ],
        script: r#"import json
import os
import numpy as np
import statsmodels.api as sm

rng = np.random.default_rng(0)
x = rng.normal(size=60)
y = 2.0 * x + 1.5 + rng.normal(scale=0.4, size=60)
X = sm.add_constant(x)
fit = sm.OLS(y, X).fit()
out = {
    "intercept": float(fit.params[0]),
    "slope": float(fit.params[1]),
    "r2": float(fit.rsquared),
    "n": int(fit.nobs),
    "pvalues": [float(v) for v in fit.pvalues],
}
path = os.path.join(os.environ["MATH_RUN_OUT_DIR"], "result.json")
with open(path, "w", encoding="utf-8") as f:
    json.dump(out, f, ensure_ascii=False, indent=2)
print(json.dumps(out, ensure_ascii=False))
"#,
        checklist: &[
            "报告样本量 n，不只报 R²",
            "残差诊断有结论（正态性/方差齐性任一项）",
            "系数写了置信区间而非只有点估计",
        ],
    },
    Template {
        id: "ode",
        name: "微分方程 / 动力系统",
        when: "状态随时间连续演化（人口、传染、传热、库存消耗）",
        assumptions: &[
            "系统封闭，无未建模的外部扰动",
            "参数在时间区间内为常数",
            "初值可观测或可合理估计",
        ],
        variables: &[
            "状态变量及其单位",
            "参数（出生率、传染率等）及量纲",
            "时间步长与积分区间",
        ],
        steps: &[
            "写出一阶方程组，逐项核对量纲",
            "选积分器（刚性用 Radau/BDF）并做步长收敛检查",
            "对参数做敏感性分析",
            "报告关键时间点的数值与守恒量偏差",
        ],
        script: r#"import json
import os
import numpy as np
from scipy.integrate import solve_ivp

def rhs(_t, y):
    return [-0.3 * y[0]]

sol = solve_ivp(rhs, (0, 10), [100.0], t_eval=np.linspace(0, 10, 11), method="RK45")
out = {
    "status": "ok" if sol.success else "failed",
    "t": [float(v) for v in sol.t],
    "y": [float(v) for v in sol.y[0]],
    "end": float(sol.y[0][-1]),
}
path = os.path.join(os.environ["MATH_RUN_OUT_DIR"], "result.json")
with open(path, "w", encoding="utf-8") as f:
    json.dump(out, f, ensure_ascii=False, indent=2)
print(json.dumps(out, ensure_ascii=False))
"#,
        checklist: &[
            "步长收敛：减半步长后结果变化在容差内",
            "守恒量或解析解对照（若存在）",
            "参数敏感性至少一组",
        ],
    },
    Template {
        id: "evaluation",
        name: "评价类（AHP / TOPSIS / 熵权）",
        when: "多指标综合评价、排序与分级",
        assumptions: &[
            "指标之间可比，且方向（正向/负向）明确",
            "判断矩阵一致性可接受（AHP：CR < 0.1）",
            "指标数据无量纲化方法已声明",
        ],
        variables: &[
            "指标集与权重来源（主观/客观）",
            "方案集与原始指标矩阵",
            "正向化处理方式",
        ],
        steps: &[
            "先做 AHP 判断矩阵一致性检验，不通过就调整或换熵权",
            "标准化后计算 TOPSIS 贴近度并排序",
            "对权重做扰动，检查排序是否稳定",
        ],
        script: r#"import json
import os
import numpy as np

# 判断矩阵一致性 CR
A = np.array([[1.0, 3.0, 5.0], [1 / 3.0, 1.0, 3.0], [1 / 5.0, 1 / 3.0, 1.0]])
vals, vecs = np.linalg.eig(A)
idx = int(np.argmax(vals.real))
lam = float(vals[idx].real)
n = A.shape[0]
ci = (lam - n) / (n - 1)
ri = {1: 0.0, 2: 0.0, 3: 0.58, 4: 0.9, 5: 1.12, 6: 1.24, 7: 1.32, 8: 1.41}[n]
cr = ci / ri if ri else 0.0
w = np.abs(vecs[:, idx].real)
w = w / w.sum()
out = {"lambda_max": lam, "CR": float(cr), "weights": [float(v) for v in w]}
path = os.path.join(os.environ["MATH_RUN_OUT_DIR"], "result.json")
with open(path, "w", encoding="utf-8") as f:
    json.dump(out, f, ensure_ascii=False, indent=2)
print(json.dumps(out, ensure_ascii=False))
"#,
        checklist: &[
            "AHP 给出 CR 并说明阈值",
            "权重扰动后排序稳定性有结论",
            "标准化方式与指标方向写明",
        ],
    },
    Template {
        id: "grey",
        name: "灰色预测 GM(1,1)",
        when: "小样本（≥4）、近似指数趋势的中短期预测",
        assumptions: &[
            "原始序列非负且近似指数规律",
            "样本量小，不适合用大样本统计推断",
            "预测步长不宜超过原始序列长度的 1/2",
        ],
        variables: &[
            "原始序列 x(0) 及其单位",
            "级比检验结果",
            "发展系数 a 与灰作用量 b",
        ],
        steps: &[
            "做级比检验，落在可容覆盖区间内才建模",
            "累加生成、构造 B 与 Y、最小二乘求 a,b",
            "回代还原并计算残差与后验差比 C",
        ],
        script: r#"import json
import os
import numpy as np

x0 = np.array([2.874, 3.278, 3.337, 3.390, 3.679], dtype=float)
x1 = np.cumsum(x0)
z1 = 0.5 * (x1[1:] + x1[:-1])
B = np.stack([-z1, np.ones_like(z1)], axis=1)
Y = x0[1:]
a, b = np.linalg.lstsq(B, Y, rcond=None)[0]
n = len(x0)
pred = [(x0[0] - b / a) * np.exp(-a * k) - (x0[0] - b / a) * np.exp(-a * (k - 1)) for k in range(1, n + 1)]
resid = x0 - np.array(pred)
out = {
    "a": float(a),
    "b": float(b),
    "predicted": [float(v) for v in pred],
    "max_abs_error": float(np.max(np.abs(resid))),
}
path = os.path.join(os.environ["MATH_RUN_OUT_DIR"], "result.json")
with open(path, "w", encoding="utf-8") as f:
    json.dump(out, f, ensure_ascii=False, indent=2)
print(json.dumps(out, ensure_ascii=False))
"#,
        checklist: &[
            "级比检验结论明确",
            "给出残差与后验差比，不只给预测值",
            "预测步长未超过样本长度的一半",
        ],
    },
    Template {
        id: "montecarlo",
        name: "蒙特卡洛 / 随机模拟",
        when: "存在随机性、解析解不可得，或需要风险评估分布",
        assumptions: &[
            "输入分布假设明确（不是「随便给个均匀分布」）",
            "样本量足以让标准误收敛（报告标准误）",
            "随机种子固定，可复现",
        ],
        variables: &[
            "随机变量及其分布参数",
            "模拟次数 N 与收敛判据",
            "输出统计量（均值/分位数/超阈概率）",
        ],
        steps: &[
            "声明每个输入的分布与依据",
            "分批模拟并检查均值/方差的收敛",
            "报告均值、95% 区间与超阈概率",
            "换种子重跑，结论应在误差范围内一致",
        ],
        script: r#"import json
import os
import numpy as np

rng = np.random.default_rng(0)
samples = []
for _ in range(20):
    x = rng.normal(loc=10.0, scale=2.0, size=10_000)
    samples.append(float(np.mean(np.exp(x))))
out = {
    "rounds": len(samples),
    "mean": float(np.mean(samples)),
    "std_error": float(np.std(samples, ddof=1) / np.sqrt(len(samples))),
    "ci95": [float(np.percentile(samples, 2.5)), float(np.percentile(samples, 97.5))],
}
path = os.path.join(os.environ["MATH_RUN_OUT_DIR"], "result.json")
with open(path, "w", encoding="utf-8") as f:
    json.dump(out, f, ensure_ascii=False, indent=2)
print(json.dumps(out, ensure_ascii=False))
"#,
        checklist: &[
            "输入分布有依据，不是随手指定",
            "报告标准误或置信区间",
            "换种子重跑结论一致",
        ],
    },
];
