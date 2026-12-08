//! 统计模块单测（独立文件，避免主文件过长）。
//!
//! 断言都是手算可验证的定值：描述统计、BH/Holm 校正、Cohen's d 方向；
//! 正态性与 Levene 只断言方向（p 落在 0..=1、明显差异被拒绝），不做脆弱的定值断言。

use super::*;

#[test]
fn descriptive_stats_are_exact() {
    let values = vec![1.0, 2.0, 3.0, 4.0, 5.0];
    let stat = describe("x", &values);
    assert_eq!(stat.n, 5);
    assert!((stat.mean - 3.0).abs() < 1e-12);
    assert!((stat.sd - 1.581_138_830_084_189_7).abs() < 1e-12);
    assert!((stat.median - 3.0).abs() < 1e-12);
    assert_eq!(stat.min, 1.0);
    assert_eq!(stat.max, 5.0);
}

#[test]
fn normality_needs_eight_samples() {
    let test = normality(&[1.0, 2.0, 3.0]);
    assert!(test.p.is_none());
    assert!(test.note.contains("< 8"));
}

#[test]
fn normality_p_is_a_valid_probability() {
    let values = vec![
        -2.10, -1.72, -1.45, -1.20, -0.98, -0.80, -0.62, -0.45, -0.28, -0.10, 0.07, 0.25, 0.44,
        0.63, 0.85, 1.08, 1.35, 1.66, 2.05, 2.51,
    ];
    let test = normality(&values);
    let p = test.p.expect("20 个样本应给出 p 值");
    assert!(p > 0.0 && p <= 1.0, "p 超出概率范围: {p}");
}

#[test]
fn bimodal_sample_is_rejected() {
    let mut values = vec![-5.2, -5.0, -4.9, -4.7, -4.5, -4.3, -4.1, -3.9, -3.7, -3.5];
    values.extend([3.5, 3.7, 3.9, 4.1, 4.3, 4.5, 4.7, 4.9, 5.0, 5.2]);
    let test = normality(&values);
    let p = test.p.expect("20 个样本应给出 p 值");
    assert!(p < 0.05, "双峰样本未被拒绝: p={p}");
}

#[test]
fn levene_detects_unequal_variance() {
    let tight: Vec<f64> = (0..10).map(|i| 5.0 + i as f64 * 0.01).collect();
    let wide: Vec<f64> = (0..10).map(|i| 5.0 + i as f64).collect();
    let test = variance_homogeneity(&[("紧".into(), tight), ("松".into(), wide)]);
    let p = test.p.expect("两组各 10 个样本，应能算");
    assert!(p < 0.05, "方差差异明显却未拒绝: p={p}");
}

#[test]
fn bh_matches_hand_computation() {
    let adjusted = bh_adjust(&[0.01, 0.02, 0.03, 0.04]);
    // BH: p_(i)*m/i → 0.04, 0.04, 0.04, 0.04
    for value in &adjusted {
        assert!((value - 0.04).abs() < 1e-12, "{adjusted:?}");
    }
    let holm = holm_adjust(&[0.01, 0.02, 0.03, 0.04]);
    // Holm: 逐项取 max(前序累计, (m-i+1)*p_i) → 0.04, 0.06, 0.06, 0.06
    assert!((holm[0] - 0.04).abs() < 1e-12, "{holm:?}");
    assert!((holm[3] - 0.06).abs() < 1e-12, "{holm:?}");
}

#[test]
fn effect_size_reports_ci() {
    let effect = two_group_effect(&[1.0, 2.0, 3.0], &[2.0, 3.0, 4.0]).unwrap();
    assert!(effect.verdict.contains("95% CI"));
    assert!(effect.statistic < 0.0, "第二组更大，d 应为负");
}

#[test]
fn analyze_flags_missing_data() {
    let report = analyze(&[], &[], "bh");
    assert_eq!(report.issues.len(), 1);
    assert!(!report.passed());
}
