//! 数值容差断言（S1-5 `numeric_verify`）：结果 + 参考值 + 容差，逐项 pass/fail。
//!
//! 判定口径：`|actual - expected| <= max(abs_tol, rel_tol * |expected|)`。
//! NaN / 无穷直接判失败而不是「差不多」——数值结论里出现 NaN 本身就是错。

use serde_json::Value;

use super::{Issue, Level};

/// 单项容差断言。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Check {
    pub(crate) label: String,
    pub(crate) actual: f64,
    pub(crate) expected: f64,
    pub(crate) abs_tol: f64,
    pub(crate) rel_tol: f64,
}

impl Check {
    /// 允许的偏差上限。
    pub(crate) fn tolerance(&self) -> f64 {
        self.abs_tol.max(self.rel_tol * self.expected.abs())
    }

    pub(crate) fn diff(&self) -> f64 {
        (self.actual - self.expected).abs()
    }

    /// 单条结论；`passed=false` 时带出实际偏差与允许偏差。
    pub(crate) fn issue(&self) -> Issue {
        if !self.actual.is_finite() || !self.expected.is_finite() {
            return Issue::error(
                "numeric",
                format!(
                    "{}：结果不是有限数（actual={}，expected={}）",
                    self.label, self.actual, self.expected
                ),
            );
        }
        let diff = self.diff();
        let tol = self.tolerance();
        if diff <= tol {
            Issue {
                level: Level::Info,
                kind: "numeric",
                message: format!(
                    "{}：通过（{} ≈ {}，偏差 {:.3e} ≤ {:.3e}）",
                    self.label, self.actual, self.expected, diff, tol
                ),
                line: None,
            }
        } else {
            Issue::error(
                "numeric",
                format!(
                    "{}：偏差 {:.3e} 超过容差 {:.3e}（actual={}，expected={}）",
                    self.label, diff, tol, self.actual, self.expected
                ),
            )
        }
    }
}

/// 从 JSON 取数：接受数字字符串（便于脚本回显）与整数/浮点。
fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn tolerance_field(item: &Value, abs_key: &str, rel_key: &str) -> (f64, f64) {
    let abs = item
        .get(abs_key)
        .and_then(number)
        .or_else(|| item.get("tolerance").and_then(number))
        .unwrap_or(1e-6);
    let rel = item.get(rel_key).and_then(number).unwrap_or(0.0);
    (abs.max(0.0), rel.max(0.0))
}

/// 解析 `checks: [{label|name, actual, expected, abs_tol|tolerance, rel_tol}]`。
pub(crate) fn parse_checks(raw: &Value) -> Result<Vec<Check>, String> {
    let items = raw
        .as_array()
        .ok_or_else(|| "checks 必须是数组".to_string())?;
    if items.is_empty() {
        return Err("checks 不能为空：至少给出一项数值断言".into());
    }
    if items.len() > 200 {
        return Err("checks 一次最多 200 项".into());
    }
    let mut out = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        let label = item
            .get("label")
            .or_else(|| item.get("name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("#{}", idx + 1));
        let actual = item
            .get("actual")
            .and_then(number)
            .ok_or_else(|| format!("{label} 缺少 actual（数字）"))?;
        let expected = item
            .get("expected")
            .or_else(|| item.get("reference"))
            .and_then(number)
            .ok_or_else(|| format!("{label} 缺少 expected（参考值）"))?;
        let (abs_tol, rel_tol) = tolerance_field(item, "abs_tol", "rel_tol");
        out.push(Check {
            label,
            actual,
            expected,
            abs_tol,
            rel_tol,
        });
    }
    Ok(out)
}

/// 逐项判定并汇总；返回 (结论列表, 是否全部通过)。
pub(crate) fn verify(checks: &[Check]) -> (Vec<Issue>, bool) {
    let issues: Vec<Issue> = checks.iter().map(Check::issue).collect();
    let passed = issues.iter().all(|i| i.level != Level::Error);
    (issues, passed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tolerance_uses_larger_of_abs_and_rel() {
        let ok = Check {
            label: "最优值".into(),
            actual: 12.000_000_4,
            expected: 12.0,
            abs_tol: 1e-6,
            rel_tol: 0.0,
        };
        assert!(ok.issue().level != Level::Error);
        let bad = Check {
            actual: 12.01,
            ..ok.clone()
        };
        assert_eq!(bad.issue().level, Level::Error);
        // 相对容差 1% 时 12.01 通过
        let rel = Check {
            rel_tol: 0.01,
            ..bad
        };
        assert_eq!(rel.issue().level, Level::Info);
    }

    #[test]
    fn nan_and_inf_are_failures() {
        let nan = Check {
            label: "x".into(),
            actual: f64::NAN,
            expected: 1.0,
            abs_tol: 1.0,
            rel_tol: 1.0,
        };
        assert!(nan.issue().message.contains("不是有限数"));
    }

    #[test]
    fn parse_accepts_strings_and_default_tolerance() {
        let checks = parse_checks(&json!([
            {"name": "R²", "actual": "0.9812", "expected": 0.98, "tolerance": 1e-3}
        ]))
        .unwrap();
        assert_eq!(checks.len(), 1);
        assert_eq!(checks[0].label, "R²");
        assert!((checks[0].actual - 0.9812).abs() < 1e-12);
        assert!((checks[0].tolerance() - 1e-3).abs() < 1e-12);
        assert!(parse_checks(&json!([])).is_err());
        assert!(parse_checks(&json!({"a": 1})).is_err());
    }

    #[test]
    fn verify_aggregates_pass_state() {
        let checks = parse_checks(&json!([
            {"label": "a", "actual": 1.0, "expected": 1.0},
            {"label": "b", "actual": 2.0, "expected": 3.0}
        ]))
        .unwrap();
        let (issues, passed) = verify(&checks);
        assert!(!passed);
        assert_eq!(issues.len(), 2);
        assert_eq!(issues.iter().filter(|i| i.level == Level::Error).count(), 1);
    }
}
