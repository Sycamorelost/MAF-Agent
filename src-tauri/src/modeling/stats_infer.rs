//! 统计推断内核：描述统计、分布函数与三类检验（S1-5）。
//!
//! 一个数都不外部依赖，全部自己算：
//! - 分布函数：Lanczos 的 lnΓ、连分式不完全 Beta、F 分布上尾概率；
//! - 正态性：D'Agostino-Pearson K²（df=2，p = exp(-K²/2)）；
//! - 方差齐性：Brown-Forsythe 版 Levene（中位数中心化）；
//! - 效应量：Cohen's d + 均值差 95% 置信区间（正态近似）。
//!
//! 样本不足或退化时返回 `p=None` 并写清原因，不给编出来的 p 值。

use super::{GroupStat, TestResult};

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

fn variance(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let m = mean(values);
    values.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (values.len() - 1) as f64
}

fn moment(values: &[f64], order: i32) -> f64 {
    let m = mean(values);
    let n = values.len() as f64;
    values.iter().map(|v| (v - m).powi(order)).sum::<f64>() / n
}

fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = sorted.len();
    if n == 0 {
        return f64::NAN;
    }
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    }
}

pub(crate) fn describe(label: &str, values: &[f64]) -> GroupStat {
    GroupStat {
        label: label.to_string(),
        n: values.len(),
        mean: if values.is_empty() {
            f64::NAN
        } else {
            mean(values)
        },
        sd: variance(values).sqrt(),
        median: median(values),
        min: values.iter().copied().fold(f64::INFINITY, f64::min),
        max: values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    }
}

/// ln Γ(x)（Lanczos 近似），用于不完全 Beta 函数。
fn gammln(xx: f64) -> f64 {
    const COF: [f64; 6] = [
        76.180_091_729_471_46,
        -86.505_320_329_416_77,
        24.014_098_240_830_91,
        -1.231_739_572_450_155,
        0.120_865_097_386_617_9e-2,
        -0.539_523_938_495_3e-5,
    ];
    let x = xx;
    let mut y = xx;
    let tmp = x + 5.5;
    let tmp = tmp - (x + 0.5) * tmp.ln();
    let mut ser = 1.000_000_000_190_015;
    for cof in COF.iter() {
        y += 1.0;
        ser += cof / y;
    }
    -tmp + (2.506_628_274_631_000_5 * ser / x).ln()
}

/// 不完全 Beta 函数的连分式部分。
fn betacf(a: f64, b: f64, x: f64) -> f64 {
    const MAXIT: usize = 200;
    const EPS: f64 = 3.0e-12;
    const FPMIN: f64 = 1.0e-300;
    let qab = a + b;
    let qap = a + 1.0;
    let qam = a - 1.0;
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < FPMIN {
        d = FPMIN;
    }
    d = 1.0 / d;
    let mut h = d;
    for m in 1..=MAXIT {
        let m = m as f64;
        let m2 = 2.0 * m;
        let aa = m * (b - m) * x / ((qam + m2) * (a + m2));
        d = 1.0 + aa * d;
        if d.abs() < FPMIN {
            d = FPMIN;
        }
        c = 1.0 + aa / c;
        if c.abs() < FPMIN {
            c = FPMIN;
        }
        d = 1.0 / d;
        h *= d * c;
        let aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
        d = 1.0 + aa * d;
        if d.abs() < FPMIN {
            d = FPMIN;
        }
        c = 1.0 + aa / c;
        if c.abs() < FPMIN {
            c = FPMIN;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < EPS {
            break;
        }
    }
    h
}

/// 正则化不完全 Beta 函数 I_x(a, b)。
fn betai(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let bt = (gammln(a + b) - gammln(a) - gammln(b) + a * x.ln() + b * (1.0 - x).ln()).exp();
    if x < (a + 1.0) / (a + b + 2.0) {
        bt * betacf(a, b, x) / a
    } else {
        1.0 - bt * betacf(b, a, 1.0 - x) / b
    }
}

/// F 分布上尾概率 P(F > f)。
fn f_sf(f: f64, df1: f64, df2: f64) -> f64 {
    if !f.is_finite() || f <= 0.0 {
        return 1.0;
    }
    betai(df2 / 2.0, df1 / 2.0, df2 / (df2 + df1 * f))
}

/// D'Agostino-Pearson 正态性检验；n < 8 时无法判定。
pub(crate) fn normality(values: &[f64]) -> TestResult {
    let name = "正态性(D'Agostino-Pearson)".to_string();
    let n = values.len();
    if n < 8 {
        return TestResult {
            name,
            statistic: f64::NAN,
            p: None,
            verdict: "无法判定".into(),
            note: format!("样本量 {n} < 8，该检验不适用；请补样本或用图检验"),
        };
    }
    let m2 = moment(values, 2);
    if m2 <= 0.0 {
        return TestResult {
            name,
            statistic: f64::NAN,
            p: None,
            verdict: "无法判定".into(),
            note: "样本方差为 0（全等值），无分布形态可检验".into(),
        };
    }
    let g1 = moment(values, 3) / m2.powf(1.5);
    let b2 = moment(values, 4) / m2.powi(2);
    let nf = n as f64;
    let y = g1 * ((nf + 1.0) * (nf + 3.0) / (6.0 * (nf - 2.0))).sqrt();
    let beta2 = 3.0 * (nf * nf + 27.0 * nf - 70.0) * (nf + 1.0) * (nf + 3.0)
        / ((nf - 2.0) * (nf + 5.0) * (nf + 7.0) * (nf + 9.0));
    let w2 = -1.0 + (2.0 * (beta2 - 1.0)).sqrt();
    let w2 = w2.max(1e-12);
    let delta = 1.0 / (0.5 * w2.ln()).abs().sqrt();
    let alpha = (2.0 / (w2 - 1.0)).abs().sqrt();
    let z1 = delta * ((y / alpha) + ((y / alpha).powi(2) + 1.0).sqrt()).ln();

    let e = 3.0 * (nf - 1.0) / (nf + 1.0);
    let varb2 =
        24.0 * nf * (nf - 2.0) * (nf - 3.0) / ((nf + 1.0).powi(2) * (nf + 3.0) * (nf + 5.0));
    let x = if varb2 > 0.0 {
        (b2 - e) / varb2.sqrt()
    } else {
        0.0
    };
    let sqrtbeta1 = 6.0 * (nf * nf - 5.0 * nf + 2.0) / ((nf + 7.0) * (nf + 9.0))
        * (6.0 * (nf + 3.0) * (nf + 5.0) / (nf * (nf - 2.0) * (nf - 3.0))).sqrt();
    let a =
        6.0 + 8.0 / sqrtbeta1 * (2.0 / sqrtbeta1 + (1.0 + 4.0 / (sqrtbeta1 * sqrtbeta1)).sqrt());
    if !a.is_finite() || a <= 4.0 {
        return TestResult {
            name,
            statistic: f64::NAN,
            p: None,
            verdict: "无法判定".into(),
            note: "峰度变换退化（极端分布），请改用图检验".into(),
        };
    }
    let term1 = 1.0 - 2.0 / (9.0 * a);
    let denom = 1.0 + x * (2.0 / (a - 4.0)).sqrt();
    if denom.abs() < 1e-12 {
        return TestResult {
            name,
            statistic: f64::NAN,
            p: None,
            verdict: "无法判定".into(),
            note: "峰度统计量分母为 0".into(),
        };
    }
    let term2 = denom.signum() * ((1.0 - 2.0 / a) / denom.abs()).powf(1.0 / 3.0);
    let z2 = (term1 - term2) / (2.0 / (9.0 * a)).sqrt();
    let k2 = z1 * z1 + z2 * z2;
    // df=2 的卡方上尾概率 = exp(-x/2)
    let p = (-k2 / 2.0).exp();
    TestResult {
        name,
        statistic: k2,
        p: Some(p),
        verdict: if p >= 0.05 {
            "未拒绝正态"
        } else {
            "拒绝正态"
        }
        .into(),
        note: format!("偏度 {g1:.3}，峰度 {b2:.3}"),
    }
}

/// Brown-Forsythe 版 Levene 方差齐性检验。
pub(crate) fn variance_homogeneity(groups: &[(String, Vec<f64>)]) -> TestResult {
    let name = "方差齐性(Levene/Brown-Forsythe)".to_string();
    let usable: Vec<&(String, Vec<f64>)> = groups.iter().filter(|(_, v)| v.len() >= 2).collect();
    if usable.len() < 2 {
        return TestResult {
            name,
            statistic: f64::NAN,
            p: None,
            verdict: "无法判定".into(),
            note: "至少需要 2 组、每组 ≥2 个样本".into(),
        };
    }
    let total: usize = usable.iter().map(|(_, v)| v.len()).sum();
    let k = usable.len() as f64;
    let mut z_all: Vec<f64> = Vec::with_capacity(total);
    let mut within = 0.0;
    let mut group_means = Vec::new();
    let mut sizes = Vec::new();
    for (_, values) in &usable {
        let med = median(values);
        let z: Vec<f64> = values.iter().map(|v| (v - med).abs()).collect();
        let zbar = mean(&z);
        within += z.iter().map(|v| (v - zbar).powi(2)).sum::<f64>();
        group_means.push(zbar);
        sizes.push(z.len() as f64);
        z_all.extend(z);
    }
    let grand = mean(&z_all);
    let between: f64 = group_means
        .iter()
        .zip(&sizes)
        .map(|(m, n)| n * (m - grand).powi(2))
        .sum();
    if within <= 0.0 {
        return TestResult {
            name,
            statistic: f64::NAN,
            p: None,
            verdict: "无法判定".into(),
            note: "组内离差为 0（各组内部完全一致），Levene 退化".into(),
        };
    }
    let df1 = k - 1.0;
    let df2 = total as f64 - k;
    let f = (df2 / df1) * (between / within);
    let p = f_sf(f, df1, df2);
    TestResult {
        name,
        statistic: f,
        p: Some(p),
        verdict: if p >= 0.05 {
            "未拒绝方差齐"
        } else {
            "方差不齐"
        }
        .into(),
        note: format!("df1={df1:.0} df2={df2:.0}"),
    }
}

/// 两组效应量：Cohen's d 与均值差 95% CI（正态近似）。
pub(crate) fn two_group_effect(a: &[f64], b: &[f64]) -> Option<TestResult> {
    if a.len() < 2 || b.len() < 2 {
        return None;
    }
    let (ma, mb) = (mean(a), mean(b));
    let (va, vb) = (variance(a), variance(b));
    let diff = ma - mb;
    let se = (va / a.len() as f64 + vb / b.len() as f64).sqrt();
    let pooled = (((a.len() - 1) as f64 * va + (b.len() - 1) as f64 * vb)
        / (a.len() + b.len() - 2) as f64)
        .sqrt();
    let d = if pooled > 0.0 {
        diff / pooled
    } else {
        f64::NAN
    };
    let (lo, hi) = (diff - 1.96 * se, diff + 1.96 * se);
    Some(TestResult {
        name: "效应量(Cohen's d)".into(),
        statistic: d,
        p: None,
        verdict: format!("均值差 {diff:.4}，95% CI [{lo:.4}, {hi:.4}]"),
        note: "CI 用正态近似（z=1.96）；样本很小请改用 t 分布或自助法".into(),
    })
}
