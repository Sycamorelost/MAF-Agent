//! 统计核验（S1-5 `stat_verify`）：正态性、方差齐性、效应量与多重比较校正。
//!
//! 所有统计量都在这里真算，不调外部库、不伪造 p 值：
//! - 正态性：D'Agostino-Pearson K²（偏度 + 峰度变换，df=2，p = exp(-K²/2)）；
//! - 方差齐性：Brown-Forsythe 版 Levene（中位数中心化），F 检验 p 值；
//! - 效应量：Cohen's d + 均值差 95% 置信区间（正态近似，报告里会标注）；
//! - 多重比较：Benjamini-Hochberg / Holm，返回校正后 p 值。
//!
//! 样本量不足时只报「无法判定」并给出所需最小样本量，绝不给一个编出来的 p 值。

use super::{Issue, Level};

#[path = "stats_infer.rs"]
mod stats_infer;

pub(crate) use stats_infer::{describe, normality, two_group_effect, variance_homogeneity};

#[path = "stats_tests.rs"]
#[cfg(test)]
mod tests;

/// 单组描述统计。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GroupStat {
    pub(crate) label: String,
    pub(crate) n: usize,
    pub(crate) mean: f64,
    pub(crate) sd: f64,
    pub(crate) median: f64,
    pub(crate) min: f64,
    pub(crate) max: f64,
}

impl GroupStat {
    pub(crate) fn render(&self) -> String {
        format!(
            "{}: n={} mean={:.4} sd={:.4} median={:.4} range=[{:.4}, {:.4}]",
            self.label, self.n, self.mean, self.sd, self.median, self.min, self.max
        )
    }
}

/// 单个检验的结论。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TestResult {
    pub(crate) name: String,
    pub(crate) statistic: f64,
    /// `None` = 无法判定（样本量不足或退化），此时 `note` 说明原因。
    pub(crate) p: Option<f64>,
    pub(crate) verdict: String,
    pub(crate) note: String,
}

impl TestResult {
    pub(crate) fn render(&self) -> String {
        let p = match self.p {
            Some(p) => format!("p={p:.4}"),
            None => "p=无法判定".into(),
        };
        let mut out = format!(
            "{}: {} stat={:.4} 判定={}",
            self.name, p, self.statistic, self.verdict
        );
        if !self.note.is_empty() {
            out.push_str(&format!("（{}）", self.note));
        }
        out
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct StatReport {
    pub(crate) issues: Vec<Issue>,
    pub(crate) groups: Vec<GroupStat>,
    pub(crate) tests: Vec<TestResult>,
}

impl StatReport {
    pub(crate) fn passed(&self) -> bool {
        self.issues.iter().all(|i| i.level != Level::Error)
    }
}

pub(crate) fn bh_adjust(pvalues: &[f64]) -> Vec<f64> {
    let m = pvalues.len();
    let mut order: Vec<usize> = (0..m).collect();
    order.sort_by(|&i, &j| {
        pvalues[i]
            .partial_cmp(&pvalues[j])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut adjusted = vec![1.0; m];
    let mut running = 1.0f64;
    for (rank, &idx) in order.iter().enumerate().rev() {
        let value = (pvalues[idx] * m as f64 / (rank as f64 + 1.0)).min(1.0);
        running = running.min(value);
        adjusted[idx] = running;
    }
    adjusted
}

/// Holm 校正（与 BH 同为「控制族错误率」的保守版本）。
pub(crate) fn holm_adjust(pvalues: &[f64]) -> Vec<f64> {
    let m = pvalues.len();
    let mut order: Vec<usize> = (0..m).collect();
    order.sort_by(|&i, &j| {
        pvalues[i]
            .partial_cmp(&pvalues[j])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut adjusted = vec![1.0; m];
    let mut running = 0.0f64;
    for (rank, &idx) in order.iter().enumerate() {
        let value = ((m - rank) as f64 * pvalues[idx]).min(1.0);
        running = running.max(value);
        adjusted[idx] = running;
    }
    adjusted
}

/// 解析 `pvalues` 数组。
pub(crate) fn parse_pvalues(raw: &serde_json::Value) -> Result<Vec<f64>, String> {
    let arr = raw
        .as_array()
        .ok_or_else(|| "pvalues 必须是数组".to_string())?;
    if arr.len() > 500 {
        return Err("pvalues 一次最多 500 个".into());
    }
    let mut out = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let v = item
            .as_f64()
            .or_else(|| item.as_str().and_then(|s| s.trim().parse().ok()))
            .ok_or_else(|| format!("pvalues 第 {} 项不是数字", idx + 1))?;
        if !(0.0..=1.0).contains(&v) {
            return Err(format!("pvalues 第 {} 项 {v} 不在 0..=1 之间", idx + 1));
        }
        out.push(v);
    }
    Ok(out)
}

/// 全量统计核验：描述统计 + 正态性 + 方差齐性 + 效应量 + 多重比较。
pub(crate) fn analyze(
    groups: &[(String, Vec<f64>)],
    pvalues: &[f64],
    correction: &str,
) -> StatReport {
    let mut report = StatReport::default();
    if groups.is_empty() && pvalues.is_empty() {
        report.issues.push(Issue::error(
            "stat",
            "没有可检验的数据：请给 groups 或 pvalues",
        ));
        return report;
    }
    for (label, values) in groups {
        if values.is_empty() {
            report
                .issues
                .push(Issue::error("stat", format!("分组「{label}」没有样本")));
            continue;
        }
        if values.iter().any(|v| !v.is_finite()) {
            report.issues.push(Issue::error(
                "stat",
                format!("分组「{label}」含 NaN/无穷，先清洗数据"),
            ));
            continue;
        }
        if values.len() < 2 {
            report.issues.push(Issue::warn(
                "stat",
                format!("分组「{label}」只有 {} 个样本，无法估计方差", values.len()),
            ));
        }
        report.groups.push(describe(label, values));
    }
    for (label, values) in groups {
        if values.len() >= 2 {
            let result = normality(values);
            if result.p.is_none() {
                report
                    .issues
                    .push(Issue::info("stat", format!("{label}：{}", result.render())));
            }
            report.tests.push(result);
        }
    }
    if groups.len() >= 2 {
        report.tests.push(variance_homogeneity(groups));
        if groups.len() == 2 {
            if let Some(effect) = two_group_effect(&groups[0].1, &groups[1].1) {
                report.tests.push(effect);
            }
        }
    }
    if !pvalues.is_empty() {
        let (adjusted, label) = if correction.eq_ignore_ascii_case("holm") {
            (holm_adjust(pvalues), "Holm")
        } else {
            (bh_adjust(pvalues), "Benjamini-Hochberg")
        };
        let flips = pvalues
            .iter()
            .zip(&adjusted)
            .filter(|(raw, adj)| **raw < 0.05 && **adj >= 0.05)
            .count();
        let raw_list = pvalues
            .iter()
            .map(|p| format!("{p:.4}"))
            .collect::<Vec<_>>()
            .join(", ");
        let adj_list = adjusted
            .iter()
            .map(|p| format!("{p:.4}"))
            .collect::<Vec<_>>()
            .join(", ");
        report.issues.push(Issue::info(
            "stat",
            format!(
                "多重比较校正({label}): 原始 p = [{raw_list}]；校正后 p = [{adj_list}]；{}",
                if flips > 0 {
                    format!("{flips} 项在 0.05 水平上不再显著")
                } else {
                    "无显著性翻转".to_string()
                }
            ),
        ));
        if flips > 0 {
            report.issues.push(Issue::warn(
                "stat",
                format!("{flips} 项结论经多重比较校正后不再显著，正文不得再按显著表述"),
            ));
        }
    }
    for test in &report.tests {
        if test.p.is_none() {
            report.issues.push(Issue::info("stat", test.render()));
        }
    }
    report
}
