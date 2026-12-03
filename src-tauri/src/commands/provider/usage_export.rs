//! 用量明细导出为格式化 Excel(.xlsx)。
//!
//! 依赖 `rust_xlsxwriter`:表头加粗着色、冻结首行、自动筛选、列宽与数字格式,
//! 明细不做条数截断,保证与页面筛选口径一致。

use chrono::{Local, TimeZone};
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook};
use serde::Serialize;

use crate::db::usage::{self, UsageEntry, UsageFilter};

#[derive(Debug, Serialize)]
pub struct UsageExportResult {
    pub path: String,
    pub rows: usize,
}

fn local_time(secs: i64) -> String {
    match Local.timestamp_opt(secs, 0).single() {
        Some(dt) => dt.format("%Y-%m-%d %H:%M:%S").to_string(),
        None => secs.to_string(),
    }
}

fn status_label(status: &str) -> &'static str {
    match status {
        "success" => "成功",
        "rate_limited" => "限流",
        _ => "失败",
    }
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "stream" => "流中断",
        "auth" => "鉴权失败",
        "server" => "服务端错误",
        "network" => "网络错误",
        "bad_request" => "请求错误",
        "rate_limited" => "限流",
        "not_supported" => "不支持",
        "parse" => "解析失败",
        _ => "其他",
    }
}

fn header_format() -> Format {
    Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x2F5B8F))
        .set_align(FormatAlign::Center)
        .set_border(FormatBorder::Thin)
}

fn cell_format() -> Format {
    Format::new().set_border(FormatBorder::Thin)
}

fn number_format() -> Format {
    Format::new()
        .set_border(FormatBorder::Thin)
        .set_num_format("#,##0")
}

fn money_format() -> Format {
    Format::new()
        .set_border(FormatBorder::Thin)
        .set_num_format("0.000000")
}

/// 汇总页的标签 / 数值格式。
fn summary_label_format() -> Format {
    Format::new().set_bold().set_border(FormatBorder::Thin)
}

fn summary_value_format(num: &str) -> Format {
    Format::new()
        .set_border(FormatBorder::Thin)
        .set_num_format(num)
}

struct Totals {
    requests: usize,
    success: usize,
    failed: usize,
    rate_limited: usize,
    input: i64,
    output: i64,
    cached: i64,
    uncached: i64,
    total: i64,
    cost_nano: i64,
    unpriced: usize,
}

fn totals_of(entries: &[UsageEntry]) -> Totals {
    let mut t = Totals {
        requests: entries.len(),
        success: 0,
        failed: 0,
        rate_limited: 0,
        input: 0,
        output: 0,
        cached: 0,
        uncached: 0,
        total: 0,
        cost_nano: 0,
        unpriced: 0,
    };
    for e in entries {
        match e.status.as_str() {
            "success" => t.success += 1,
            "rate_limited" => {
                t.rate_limited += 1;
                t.failed += 1;
            }
            _ => t.failed += 1,
        }
        let input = e.input_tokens.unwrap_or(0);
        t.input += input;
        t.output += e.output_tokens.unwrap_or(0);
        t.total += e.total_tokens.unwrap_or(0);
        // 厂商未上报缓存:计入未知,不按 0 命中处理(与页面口径一致)
        if let Some(cached) = e.cached_tokens {
            t.cached += cached;
            t.uncached += (input - cached).max(0);
        }
        match e.cost_nano {
            Some(nano) => t.cost_nano += nano,
            None => t.unpriced += 1,
        }
    }
    t
}

fn build_workbook(entries: &[UsageEntry], filter: &UsageFilter) -> Result<Workbook, String> {
    let header = header_format();
    let cell = cell_format();
    let num = number_format();
    let money = money_format();

    let mut wb = Workbook::new();
    {
        let ws = wb.add_worksheet();
        ws.set_name("用量明细")
            .map_err(|e| format!("设置表名失败:{e}"))?;
        let headers = [
            "时间",
            "服务商",
            "模型",
            "助手",
            "槽位",
            "Key",
            "状态",
            "错误类型",
            "输入Token",
            "输出Token",
            "缓存命中",
            "合计Token",
            "首字(ms)",
            "总耗时(ms)",
            "成本(元)",
            "计价来源",
        ];
        for (col, title) in headers.iter().enumerate() {
            ws.write_string_with_format(0, col as u16, *title, &header)
                .map_err(|e| format!("写表头失败:{e}"))?;
        }
        let widths = [
            20.0, 14.0, 28.0, 20.0, 14.0, 22.0, 16.0, 12.0, 12.0, 12.0, 12.0, 12.0, 10.0, 11.0,
            13.0, 14.0,
        ];
        for (col, width) in widths.iter().enumerate() {
            ws.set_column_width(col as u16, *width)
                .map_err(|e| format!("设置列宽失败:{e}"))?;
        }
        for (row, e) in entries.iter().enumerate() {
            let r = row as u32 + 1;
            let slot = match &e.slot_label {
                Some(label) if !label.is_empty() => format!("#{}({})", e.slot_id, label),
                _ => format!("#{}", e.slot_id),
            };
            let status = match &e.error_kind {
                Some(kind) if e.status != "success" => {
                    format!("{} · {}", status_label(&e.status), kind_label(kind))
                }
                _ => status_label(&e.status).to_string(),
            };
            let texts: [(u16, String); 8] = [
                (0, local_time(e.created_at)),
                (1, e.provider_id.clone()),
                (2, e.model_id.clone()),
                (3, e.agent_name.clone().unwrap_or_else(|| "—".into())),
                (4, slot),
                (5, e.key_masked.clone().unwrap_or_else(|| "—".into())),
                (6, status),
                (7, e.cost_source.clone().unwrap_or_default()),
            ];
            for (col, text) in texts.iter() {
                ws.write_string_with_format(r, *col, text.as_str(), &cell)
                    .map_err(|e| format!("写单元格失败:{e}"))?;
            }
            let numbers: [(u16, i64); 6] = [
                (8, e.input_tokens.unwrap_or(0)),
                (9, e.output_tokens.unwrap_or(0)),
                (10, e.cached_tokens.unwrap_or(0)),
                (11, e.total_tokens.unwrap_or(0)),
                (12, e.first_token_ms.unwrap_or(0)),
                (13, e.total_ms.unwrap_or(0)),
            ];
            for (col, value) in numbers.iter() {
                ws.write_number_with_format(r, *col, *value as f64, &num)
                    .map_err(|e| format!("写数字失败:{e}"))?;
            }
            match e.cost_nano {
                Some(nano) => ws
                    .write_number_with_format(r, 14, nano as f64 / 1e9, &money)
                    .map_err(|err| format!("写成本失败:{err}"))?,
                None => ws
                    .write_string_with_format(r, 14, "未计价", &cell)
                    .map_err(|err| format!("写成本失败:{err}"))?,
            };
        }
        let last_row = entries.len() as u32;
        let last_col = headers.len() as u16 - 1;
        if last_row > 0 {
            ws.autofilter(0, 0, last_row, last_col)
                .map_err(|e| format!("设置筛选失败:{e}"))?;
        }
        ws.set_freeze_panes(1, 0)
            .map_err(|e| format!("冻结首行失败:{e}"))?;
    }

    let t = totals_of(entries);
    let ws = wb.add_worksheet();
    ws.set_name("汇总")
        .map_err(|e| format!("设置表名失败:{e}"))?;
    let label = summary_label_format();
    let rows: [(&str, String, &str); 12] = [
        (
            "统计范围",
            format!(
                "{} ~ {}",
                local_time(filter.since),
                filter
                    .until
                    .map(local_time)
                    .unwrap_or_else(|| "至今".into())
            ),
            "text",
        ),
        ("请求总数", t.requests.to_string(), "#,##0"),
        ("成功", t.success.to_string(), "#,##0"),
        ("失败(含限流)", t.failed.to_string(), "#,##0"),
        ("限流", t.rate_limited.to_string(), "#,##0"),
        ("输入 Token", t.input.to_string(), "#,##0"),
        ("输出 Token", t.output.to_string(), "#,##0"),
        ("缓存命中 Token", t.cached.to_string(), "#,##0"),
        ("未命中 Token", t.uncached.to_string(), "#,##0"),
        ("合计 Token", t.total.to_string(), "#,##0"),
        (
            "成本合计(元)",
            format!("{:.9}", t.cost_nano as f64 / 1e9),
            "0.000000000",
        ),
        ("未计价请求", t.unpriced.to_string(), "#,##0"),
    ];
    ws.set_column_width(0, 20.0).map_err(|e| e.to_string())?;
    ws.set_column_width(1, 32.0).map_err(|e| e.to_string())?;
    for (i, (name, value, fmt)) in rows.iter().enumerate() {
        let r = i as u32;
        ws.write_string_with_format(r, 0, *name, &label)
            .map_err(|e| format!("写汇总失败:{e}"))?;
        if *fmt == "text" {
            ws.write_string_with_format(r, 1, value.as_str(), &cell)
                .map_err(|e| format!("写汇总失败:{e}"))?;
        } else if *fmt == "#,##0" {
            let v: i64 = value.parse().unwrap_or(0);
            ws.write_number_with_format(r, 1, v as f64, &summary_value_format(fmt))
                .map_err(|e| format!("写汇总失败:{e}"))?;
        } else {
            let v: f64 = value.parse().unwrap_or(0.0);
            ws.write_number_with_format(r, 1, v, &summary_value_format(fmt))
                .map_err(|e| format!("写汇总失败:{e}"))?;
        }
    }
    Ok(wb)
}

/// 导出当前筛选范围内的全部用量明细。
// 10 个参数即前端 command 契约(筛选条件 + 导出路径令牌 + 覆盖开关),签名不能收敛
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn export_usage_entries_xlsx(
    tokens: tauri::State<'_, crate::export::ExportPathTokens>,
    dimension: Option<String>,
    key: Option<String>,
    days: u32,
    from: Option<i64>,
    to: Option<i64>,
    hour_from: Option<u32>,
    hour_to: Option<u32>,
    token: String,
    overwrite: bool,
) -> Result<UsageExportResult, String> {
    let dim = dimension.as_deref().map(|d| match d {
        "provider" | "key" | "agent" => d,
        _ => "model",
    });
    let filter = UsageFilter::new(days, from, to, hour_from, hour_to);
    let entries = usage::entries_all_filtered(&filter, dim, key.as_deref())?;
    let picked = tokens.resolve(&token)?;
    let target = crate::export::ensure_export_path(&picked.display().to_string(), "xlsx")?;
    crate::export::ensure_writable(&target, overwrite)?;
    let mut wb = build_workbook(&entries, &filter)?;
    wb.save(&target)
        .map_err(|e| format!("保存 Excel 失败:{e}"))?;
    Ok(UsageExportResult {
        path: target.display().to_string(),
        rows: entries.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: i64, cached: Option<i64>, cost: Option<i64>) -> UsageEntry {
        UsageEntry {
            id,
            provider_id: "deepseek".into(),
            model_id: "deepseek-flash".into(),
            slot_id: 1,
            slot_label: Some("主 Key".into()),
            key_masked: Some("sk-***".into()),
            status: "success".into(),
            error_kind: None,
            input_tokens: Some(100),
            output_tokens: Some(20),
            total_tokens: Some(120),
            reasoning_tokens: None,
            cached_tokens: cached,
            cache_write_tokens: None,
            uncached_input_tokens: None,
            cache_mode: None,
            first_token_ms: Some(300),
            total_ms: Some(1200),
            created_at: 1_700_000_000,
            agent_id: None,
            agent_name: None,
            cost_nano: cost,
            pricing_snapshot: None,
            cost_source: Some("model_card".into()),
        }
    }

    #[test]
    fn totals_count_cache_and_unpriced() {
        let t = totals_of(&[entry(1, Some(40), Some(1000)), entry(2, None, None)]);
        assert_eq!(t.requests, 2);
        assert_eq!(t.cached, 40);
        assert_eq!(t.uncached, 60);
        assert_eq!(t.input, 200);
        assert_eq!(t.unpriced, 1);
    }

    #[test]
    fn workbook_saves_formatted_xlsx() {
        let dir = std::env::temp_dir().join(format!("usage-xlsx-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let filter = UsageFilter::new(30, None, None, None, None);
        let mut wb = build_workbook(&[entry(1, Some(40), Some(1000))], &filter).unwrap();
        let path = dir.join("usage.xlsx");
        wb.save(&path).unwrap();
        // 真机/人工复核:设置 MYAGENT_USAGE_XLSX 时额外保留一份样本
        if let Some(target) = std::env::var_os("MYAGENT_USAGE_XLSX") {
            std::fs::copy(&path, &target).unwrap();
        }
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"PK"));
        assert!(bytes.len() > 2000);
        let _ = std::fs::remove_dir_all(dir);
    }
}
