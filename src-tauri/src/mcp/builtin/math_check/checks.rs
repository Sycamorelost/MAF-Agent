//! `math_check` 的正文类校验：符号与量纲、数据契约、数值容差、统计检验。
//!
//! 每个 action 只做机械判定，读文件一律限制在工作区内。

use std::path::Path;

use serde_json::Value;

use super::read_text;
use crate::modeling::{contract, count_errors, numbers, render_issues, stats, symbols};

pub(super) fn symbols_action(args: &Value, root: &Path) -> (String, bool) {
    let raw = match args.get("text_path").and_then(Value::as_str) {
        Some(path) if !path.trim().is_empty() => path.trim().to_string(),
        _ => {
            return (
                "[math_check] action=symbols status=failed\n[error] 需要 text_path（工作区内的 markdown 正文路径）"
                    .into(),
                false,
            );
        }
    };
    let text = match read_text(root, &raw) {
        Ok(v) => v,
        Err(e) => {
            return (
                format!("[math_check] action=symbols status=failed\n[error] {e}"),
                false,
            );
        }
    };
    let audit = symbols::audit(&text);
    let errors = count_errors(&audit.issues);
    let mut out = format!(
        "[math_check] action=symbols status={} symbols={} equations_checked={} equations_skipped={}\n",
        if errors == 0 { "ok" } else { "failed" },
        audit.rows.len(),
        audit.checked_equations,
        audit.skipped_equations
    );
    if !audit.rows.is_empty() {
        out.push_str("[symbols]\n");
        for row in &audit.rows {
            out.push_str(&format!(
                "- {} = {}（单位 {}）\n",
                row.symbol,
                if row.meaning.is_empty() {
                    "-"
                } else {
                    &row.meaning
                },
                if row.unit.is_empty() { "-" } else { &row.unit }
            ));
        }
    }
    if !audit.issues.is_empty() {
        out.push_str("[issues]\n");
        out.push_str(&render_issues(&audit.issues));
        out.push('\n');
    }
    (out, errors == 0)
}

pub(super) fn contract_action(args: &Value, root: &Path) -> (String, bool) {
    let Some(raw) = args.get("data_path").and_then(Value::as_str) else {
        return (
            "[math_check] action=contract status=failed\n[error] 需要 data_path（工作区内的 CSV/TSV 路径）"
                .into(),
            false,
        );
    };
    let abs = match crate::fs::paths::ensure_within(root, Path::new(raw)) {
        Ok(v) => v,
        Err(e) => {
            return (
                format!("[math_check] action=contract status=failed\n[error] {e}"),
                false,
            );
        }
    };
    let specs = match args.get("contract") {
        Some(value) if !value.is_null() => match contract::parse_specs(value) {
            Ok(v) => v,
            Err(e) => {
                return (
                    format!("[math_check] action=contract status=failed\n[error] {e}"),
                    false,
                );
            }
        },
        _ => Vec::new(),
    };
    let default_rate = args
        .get("max_missing_rate")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let report = match contract::check_csv(&abs, &specs, default_rate) {
        Ok(v) => v,
        Err(e) => {
            return (
                format!("[math_check] action=contract status=failed\n[error] {e}"),
                false,
            );
        }
    };
    let passed = report.passed();
    let mut out = format!(
        "[math_check] action=contract status={} rows={} columns={}\n",
        if passed { "ok" } else { "failed" },
        report.rows,
        report.columns.len()
    );
    for column in &report.columns {
        out.push_str(&format!("- {}\n", column.render()));
    }
    if !report.issues.is_empty() {
        out.push_str("[issues]\n");
        out.push_str(&render_issues(&report.issues));
        out.push('\n');
    }
    (out, passed)
}

pub(super) fn numeric_action(args: &Value, root: &Path) -> (String, bool) {
    let checks = match args.get("checks") {
        Some(value) if !value.is_null() => numbers::parse_checks(value),
        _ => match args.get("results_path").and_then(Value::as_str) {
            Some(path) => read_text(root, path)
                .and_then(|text| {
                    serde_json::from_str::<Value>(&text)
                        .map_err(|e| format!("结果文件不是合法 JSON: {e}"))
                })
                .and_then(|value| {
                    numbers::parse_checks(value.get("checks").unwrap_or(&Value::Null))
                }),
            None => Err("需要 checks 数组，或 results_path 指向 {\"checks\": [...]}".to_string()),
        },
    };
    let checks = match checks {
        Ok(v) => v,
        Err(e) => {
            return (
                format!("[math_check] action=numeric status=failed\n[error] {e}"),
                false,
            );
        }
    };
    let (issues, passed) = numbers::verify(&checks);
    let mut out = format!(
        "[math_check] action=numeric status={} checks={} failed={}\n",
        if passed { "ok" } else { "failed" },
        checks.len(),
        issues
            .iter()
            .filter(|i| i.level == crate::modeling::Level::Error)
            .count()
    );
    out.push_str(&render_issues(&issues));
    out.push('\n');
    (out, passed)
}

pub(super) fn parse_groups(value: &Value) -> Result<Vec<(String, Vec<f64>)>, String> {
    let items = value
        .as_array()
        .ok_or_else(|| "groups 必须是数组".to_string())?;
    if items.len() > 50 {
        return Err("groups 一次最多 50 组".into());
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
            .unwrap_or_else(|| format!("组{}", idx + 1));
        let raw = item
            .get("values")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("分组「{label}」缺少 values 数组"))?;
        if raw.len() > 100_000 {
            return Err(format!("分组「{label}」样本超过 10 万,请先抽样"));
        }
        let mut values = Vec::with_capacity(raw.len());
        for (i, v) in raw.iter().enumerate() {
            let parsed = v
                .as_f64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
                .ok_or_else(|| format!("分组「{label}」第 {} 个样本不是数字", i + 1))?;
            values.push(parsed);
        }
        out.push((label, values));
    }
    Ok(out)
}

pub(super) fn stat_action(args: &Value, root: &Path) -> (String, bool) {
    let groups = match args.get("groups") {
        Some(value) if !value.is_null() => parse_groups(value),
        _ => match args.get("groups_path").and_then(Value::as_str) {
            Some(path) => read_text(root, path).and_then(|text| {
                serde_json::from_str::<Value>(&text)
                    .map_err(|e| format!("分组文件不是合法 JSON: {e}"))
                    .and_then(|value| parse_groups(value.get("groups").unwrap_or(&Value::Null)))
            }),
            None => Err("需要 groups 数组，或 groups_path 指向 {\"groups\": [...]}".to_string()),
        },
    };
    let groups = match groups {
        Ok(v) => v,
        Err(e) => {
            return (
                format!("[math_check] action=stat status=failed\n[error] {e}"),
                false,
            );
        }
    };
    let pvalues = match args.get("pvalues") {
        Some(value) if !value.is_null() => match stats::parse_pvalues(value) {
            Ok(v) => v,
            Err(e) => {
                return (
                    format!("[math_check] action=stat status=failed\n[error] {e}"),
                    false,
                );
            }
        },
        _ => Vec::new(),
    };
    let correction = args
        .get("correction")
        .and_then(Value::as_str)
        .unwrap_or("bh");
    let report = stats::analyze(&groups, &pvalues, correction);
    let passed = report.passed();
    let mut out = format!(
        "[math_check] action=stat status={} groups={} tests={}\n",
        if passed { "ok" } else { "failed" },
        report.groups.len(),
        report.tests.len()
    );
    for group in &report.groups {
        out.push_str(&format!("- {}\n", group.render()));
    }
    for test in &report.tests {
        out.push_str(&format!("- {}\n", test.render()));
    }
    if !report.issues.is_empty() {
        out.push_str("[issues]\n");
        out.push_str(&render_issues(&report.issues));
        out.push('\n');
    }
    (out, passed)
}
