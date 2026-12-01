//! 表格与图表的严格输入校验;超限或数据不完整时显式报错。

use serde_json::Value;

use super::super::formula::convert_text;
use super::super::slides::{SlideChart, SlideTable};

const MAX_TABLE_COLS: usize = 8;
const MAX_TABLE_ROWS: usize = 10;
const MAX_CELL_CHARS: usize = 60;
const MAX_CHART_CATEGORIES: usize = 12;
const MAX_CHART_SERIES: usize = 3;

pub(super) fn check_len(text: &str, max: usize, label: &str) -> Result<(), String> {
    let n = text.chars().count();
    if n > max {
        Err(format!(
            "{label} 为 {n} 字符,超过 {max} 字符上限;请精简后重试"
        ))
    } else {
        Ok(())
    }
}

fn text_of(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_string()
}

pub(super) fn parse_table(
    value: Option<&Value>,
    page: usize,
    raw_tex: &mut Vec<String>,
    degraded: &mut bool,
) -> Result<Option<SlideTable>, String> {
    let Some(t) = value else { return Ok(None) };
    let raw_header = t
        .get("headers")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("第 {page} 页 table.headers 必须是数组"))?;
    let raw_rows = t
        .get("rows")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("第 {page} 页 table.rows 必须是数组"))?;
    if raw_header.len() > MAX_TABLE_COLS
        || raw_rows
            .iter()
            .any(|r| r.as_array().is_some_and(|a| a.len() > MAX_TABLE_COLS))
    {
        return Err(format!("第 {page} 页表格超过 {MAX_TABLE_COLS} 列上限"));
    }
    if raw_rows.is_empty() || raw_rows.len() > MAX_TABLE_ROWS {
        return Err(format!(
            "第 {page} 页表格数据行需在 1..{MAX_TABLE_ROWS} 之间"
        ));
    }
    let mut header = Vec::new();
    for cell in raw_header {
        let (text, d) = convert_text(&text_of(cell), raw_tex);
        *degraded |= d;
        check_len(&text, MAX_CELL_CHARS, &format!("第 {page} 页表格单元格"))?;
        header.push(text);
    }
    let mut rows = Vec::new();
    for row in raw_rows {
        let cells = row
            .as_array()
            .ok_or_else(|| format!("第 {page} 页表格每行必须是数组"))?;
        let mut out = Vec::new();
        for cell in cells {
            let (text, d) = convert_text(&text_of(cell), raw_tex);
            *degraded |= d;
            check_len(&text, MAX_CELL_CHARS, &format!("第 {page} 页表格单元格"))?;
            out.push(text);
        }
        rows.push(out);
    }
    let cols = header
        .len()
        .max(rows.iter().map(Vec::len).max().unwrap_or(0));
    if cols == 0 {
        return Err(format!("第 {page} 页表格至少需要一列"));
    }
    header.resize(cols, String::new());
    Ok(Some(SlideTable { header, rows }))
}

/// 图表数据完整校验:不截断标签、不丢弃系列或数值。
pub(super) fn parse_chart(v: &Value, page: usize) -> Result<SlideChart, String> {
    let raw_categories = v
        .get("categories")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("第 {page} 页 chart.categories 必须是数组"))?;
    if raw_categories.is_empty() || raw_categories.len() > MAX_CHART_CATEGORIES {
        return Err(format!(
            "第 {page} 页图表分类需在 1..{MAX_CHART_CATEGORIES} 之间"
        ));
    }
    let mut categories = Vec::new();
    for c in raw_categories {
        let text = text_of(c);
        check_len(&text, 24, &format!("第 {page} 页图表分类标签"))?;
        categories.push(text);
    }
    let raw_series = v
        .get("series")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("第 {page} 页 chart.series 必须是数组"))?;
    if raw_series.is_empty() || raw_series.len() > MAX_CHART_SERIES {
        return Err(format!(
            "第 {page} 页图表系列需在 1..{MAX_CHART_SERIES} 之间"
        ));
    }
    let mut series = Vec::new();
    for s in raw_series {
        let name = s.get("name").and_then(Value::as_str).unwrap_or("").trim();
        check_len(name, 24, &format!("第 {page} 页图表系列名"))?;
        let raw_values = s
            .get("values")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("第 {page} 页图表 series.values 必须是数组"))?;
        if raw_values.len() != categories.len() {
            return Err(format!(
                "第 {page} 页图表系列 `{name}` 的数值数 {} 与分类数 {} 不一致",
                raw_values.len(),
                categories.len()
            ));
        }
        let values = raw_values
            .iter()
            .map(|v| {
                v.as_f64()
                    .ok_or_else(|| format!("第 {page} 页图表系列 `{name}` 含非数值"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        series.push((name.to_string(), values));
    }
    let kind = v
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("bar")
        .trim();
    let title = v.get("title").and_then(Value::as_str).unwrap_or("").trim();
    let unit = v.get("unit").and_then(Value::as_str).unwrap_or("").trim();
    let source = v.get("source").and_then(Value::as_str).unwrap_or("").trim();
    for (text, max, label) in [
        (kind, 24, "类型"),
        (title, 40, "标题"),
        (unit, 16, "单位"),
        (source, 60, "来源"),
    ] {
        check_len(text, max, &format!("第 {page} 页图表{label}"))?;
    }
    Ok(SlideChart {
        kind: kind.into(),
        title: title.into(),
        categories,
        series,
        unit: unit.into(),
        source: source.into(),
    })
}
