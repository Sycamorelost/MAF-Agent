//! 输入数据契约（pandera 思路）：列名、类型、缺失率、取值范围。
//!
//! 契约可以显式给出，也可以由调用方要求「先推断再确认」：推断结果只是事实描述，
//! 违规判定一律以显式契约为准。违规即阻断求解——数据不对，后面的数字全都不算数。

use std::path::Path;

use serde_json::Value;

use super::Issue;
use super::csv::{is_missing, looks_like_bool, looks_like_date, parse_csv};

/// 一次读取的字节上限，避免把巨型 CSV 拖进内存。
const MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Number,
    Text,
    Date,
    Bool,
    Any,
}

impl Kind {
    fn parse(raw: &str) -> Option<Self> {
        Some(match raw.trim().to_ascii_lowercase().as_str() {
            "number" | "numeric" | "float" | "int" | "integer" | "数值" | "数字" => {
                Self::Number
            }
            "text" | "string" | "str" | "文本" | "字符串" => Self::Text,
            "date" | "datetime" | "日期" => Self::Date,
            "bool" | "boolean" | "布尔" => Self::Bool,
            "any" | "任意" => Self::Any,
            _ => return None,
        })
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Text => "text",
            Self::Date => "date",
            Self::Bool => "bool",
            Self::Any => "any",
        }
    }
}

/// 单列契约。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ColumnSpec {
    pub(crate) name: String,
    pub(crate) kind: Kind,
    pub(crate) required: bool,
    pub(crate) min: Option<f64>,
    pub(crate) max: Option<f64>,
    pub(crate) max_missing_rate: Option<f64>,
}

impl ColumnSpec {
    /// 只推断不校验时的占位契约。
    #[allow(dead_code)]
    fn any(name: &str) -> Self {
        Self {
            name: name.to_string(),
            kind: Kind::Any,
            required: false,
            min: None,
            max: None,
            max_missing_rate: None,
        }
    }
}

/// 解析 `contract: [{name, type, required, min, max, max_missing_rate}]`。
pub(crate) fn parse_specs(value: &Value) -> Result<Vec<ColumnSpec>, String> {
    let items = value
        .as_array()
        .ok_or_else(|| "contract 必须是数组（每列一项）".to_string())?;
    if items.is_empty() {
        return Err("contract 不能为空；留空表示只推断不校验".into());
    }
    if items.len() > 200 {
        return Err("contract 一次最多 200 列".into());
    }
    let mut out = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .ok_or_else(|| format!("contract 第 {} 项缺少 name", idx + 1))?;
        let kind = match item.get("type").and_then(Value::as_str) {
            None => Kind::Any,
            Some(raw) => Kind::parse(raw).ok_or_else(|| {
                format!("列 {name} 的 type「{raw}」不支持（number/text/date/bool/any）")
            })?,
        };
        let num = |key: &str| -> Option<f64> {
            item.get(key).and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
            })
        };
        let missing = num("max_missing_rate").or_else(|| num("missing_rate"));
        if let Some(rate) = missing
            && !(0.0..=1.0).contains(&rate)
        {
            return Err(format!("列 {name} 的 max_missing_rate 必须在 0..=1 之间"));
        }
        out.push(ColumnSpec {
            name,
            kind,
            required: item
                .get("required")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            min: num("min"),
            max: num("max"),
            max_missing_rate: missing,
        });
    }
    Ok(out)
}

/// 单列结案的统计事实。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ColumnReport {
    pub(crate) name: String,
    pub(crate) kind: &'static str,
    pub(crate) missing: usize,
    pub(crate) rows: usize,
    pub(crate) min: Option<f64>,
    pub(crate) max: Option<f64>,
}

impl ColumnReport {
    pub(crate) fn missing_rate(&self) -> f64 {
        if self.rows == 0 {
            0.0
        } else {
            self.missing as f64 / self.rows as f64
        }
    }

    pub(crate) fn render(&self) -> String {
        let range = match (self.min, self.max) {
            (Some(lo), Some(hi)) => format!("范围 [{lo}, {hi}]"),
            _ => "范围 -".into(),
        };
        format!(
            "{}: type={} rows={} missing={} ({:.1}%) {range}",
            self.name,
            self.kind,
            self.rows,
            self.missing,
            self.missing_rate() * 100.0
        )
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ContractReport {
    pub(crate) issues: Vec<Issue>,
    pub(crate) columns: Vec<ColumnReport>,
    pub(crate) rows: usize,
}

impl ContractReport {
    pub(crate) fn passed(&self) -> bool {
        self.issues.iter().all(|i| i.level != super::Level::Error)
    }
}

pub(crate) fn check_csv(
    path: &Path,
    specs: &[ColumnSpec],
    default_missing_rate: f64,
) -> Result<ContractReport, String> {
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("读取数据文件失败 `{}`: {e}", path.display()))?;
    if meta.len() as usize > MAX_BYTES {
        return Err(format!("数据文件超过 8 MiB 上限：{}", path.display()));
    }
    let bytes =
        std::fs::read(path).map_err(|e| format!("读取数据文件失败 `{}`: {e}", path.display()))?;
    let text = String::from_utf8(bytes).map_err(|e| format!("数据文件不是 UTF-8 文本: {e}"))?;
    let mut rows = parse_csv(&text);
    if rows.len() < 2 {
        return Err("数据文件至少需要表头 + 1 行数据".into());
    }
    let header = rows.remove(0);
    let names: Vec<String> = header.iter().map(|h| h.trim().to_string()).collect();
    let mut report = ContractReport {
        rows: rows.len(),
        ..ContractReport::default()
    };
    if names.iter().any(|n| n.is_empty()) {
        report
            .issues
            .push(Issue::error("contract", "表头存在空列名"));
    }
    let mut seen = std::collections::BTreeSet::new();
    for name in &names {
        if !seen.insert(name.clone()) {
            report
                .issues
                .push(Issue::error("contract", format!("表头列名重复：{name}")));
        }
    }

    // 按列统计事实。
    for (col, name) in names.iter().enumerate() {
        let mut missing = 0usize;
        let mut numeric = 0usize;
        let mut dated = 0usize;
        let mut boolean = 0usize;
        let mut present = 0usize;
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for row in &rows {
            let raw = row.get(col).map(String::as_str).unwrap_or("");
            if is_missing(raw) {
                missing += 1;
                continue;
            }
            present += 1;
            if let Ok(v) = raw.trim().parse::<f64>() {
                numeric += 1;
                lo = lo.min(v);
                hi = hi.max(v);
            }
            if looks_like_date(raw) {
                dated += 1;
            }
            if looks_like_bool(raw) {
                boolean += 1;
            }
        }
        let kind = if present > 0 && numeric == present {
            "number"
        } else if present > 0 && dated == present {
            "date"
        } else if present > 0 && boolean == present {
            "bool"
        } else {
            "text"
        };
        report.columns.push(ColumnReport {
            name: name.clone(),
            kind,
            missing,
            rows: rows.len(),
            min: if numeric > 0 { Some(lo) } else { None },
            max: if numeric > 0 { Some(hi) } else { None },
        });
    }

    if specs.is_empty() {
        report.issues.push(Issue::info(
            "contract",
            format!(
                "未提供契约，已推断 {} 列（把 rows 里的 type/范围抄进 contract 才能阻断违规）",
                report.columns.len()
            ),
        ));
        return Ok(report);
    }

    // 按契约校验。
    for spec in specs {
        let Some(report_col) = report.columns.iter().find(|c| c.name == spec.name) else {
            if spec.required {
                report.issues.push(Issue::error(
                    "contract",
                    format!("缺少必备列「{}」", spec.name),
                ));
            }
            continue;
        };
        if spec.kind != Kind::Any && report_col.kind != spec.kind.as_str() {
            report.issues.push(Issue::error(
                "contract",
                format!(
                    "列「{}」类型不符：契约 {}，数据推断 {}",
                    spec.name,
                    spec.kind.as_str(),
                    report_col.kind
                ),
            ));
        }
        let limit = spec.max_missing_rate.unwrap_or(default_missing_rate);
        let rate = report_col.missing_rate();
        if rate > limit + f64::EPSILON {
            report.issues.push(Issue::error(
                "contract",
                format!(
                    "列「{}」缺失率 {:.1}% 超过上限 {:.1}%",
                    spec.name,
                    rate * 100.0,
                    limit * 100.0
                ),
            ));
        }
        if let Some(lo) = spec.min
            && report_col.min.is_some_and(|v| v < lo)
        {
            report.issues.push(Issue::error(
                "contract",
                format!(
                    "列「{}」存在低于下限 {lo} 的取值（实际最小 {}）",
                    spec.name,
                    report_col.min.unwrap_or_default()
                ),
            ));
        }
        if let Some(hi) = spec.max
            && report_col.max.is_some_and(|v| v > hi)
        {
            report.issues.push(Issue::error(
                "contract",
                format!(
                    "列「{}」存在高于上限 {hi} 的取值（实际最大 {}）",
                    spec.name,
                    report_col.max.unwrap_or_default()
                ),
            ));
        }
    }
    let declared: std::collections::BTreeSet<&str> =
        specs.iter().map(|s| s.name.as_str()).collect();
    let extra: Vec<&String> = names
        .iter()
        .filter(|n| !declared.contains(n.as_str()))
        .collect();
    if !extra.is_empty() {
        report.issues.push(Issue::info(
            "contract",
            format!(
                "数据里存在契约未声明的列：{}",
                extra
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join("、")
            ),
        ));
    }
    Ok(report)
}
