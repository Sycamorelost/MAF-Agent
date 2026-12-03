//! 独立数据图表导出:ChartSpec 或常用 ECharts option → PNG/SVG。

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::chart::ChartSpec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputFormat {
    Png,
    Svg,
}

impl OutputFormat {
    fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "png" => Ok(Self::Png),
            "svg" => Ok(Self::Svg),
            _ => Err("chart_export 的 format 仅支持 png / svg".into()),
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Svg => "svg",
        }
    }
}

pub(super) async fn exec(args: &Value, session_id: Option<&str>) -> (String, bool) {
    match run(args, session_id) {
        Ok(message) => (message, true),
        Err(error) => (format!("数据图表导出失败:{error}"), false),
    }
}

fn run(args: &Value, session_id: Option<&str>) -> Result<String, String> {
    let root = crate::fs::paths::resolve_workspace_root(session_id)?;
    run_with_root(args, session_id, &root)
}

fn run_with_root(args: &Value, session_id: Option<&str>, root: &Path) -> Result<String, String> {
    let format = OutputFormat::parse(args.get("format").and_then(Value::as_str).unwrap_or("png"))?;
    let chart = args
        .get("chart")
        .filter(|v| v.is_object())
        .ok_or("chart 必须是 ChartSpec 或 ECharts option 对象")?;
    let spec = ChartSpec::from_document_json(chart)?;
    let bytes = match format {
        OutputFormat::Png => spec.render_png()?,
        OutputFormat::Svg => spec.render_svg()?.into_bytes(),
    };
    let target = target_path(args, root, format)?;
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建输出目录失败:{e}"))?;
    }
    std::fs::write(&target, &bytes).map_err(|e| format!("写入数据图表失败:{e}"))?;
    let path = crate::fs::paths::rel_of(root, &target)
        .unwrap_or_else(|_| target.display().to_string().replace('\\', "/"));
    let name = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("chart");
    let (note, registered) = crate::deliverables::present(
        session_id,
        &json!({"path":path,"kind":"image","name":name,"note":"独立数据图表导出"}),
    );
    if !registered && session_id.is_some() {
        log::warn!("登记数据图表产物失败:{note}");
    }
    Ok(format!(
        "已导出数据图表:{path}({} KB){}",
        bytes.len() / 1024,
        if registered { ",已登记产物" } else { "" }
    ))
}

fn target_path(args: &Value, root: &Path, format: OutputFormat) -> Result<PathBuf, String> {
    let explicit = args
        .get("path")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let mut target = if explicit.is_empty() {
        root.join("outputs")
            .join("charts")
            .join(format!("chart.{}", format.extension()))
    } else {
        crate::fs::paths::resolve_guarded(root, explicit)?
    };
    target.set_extension(format.extension());
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_chart_spec_and_echarts_option() {
        let root = std::env::temp_dir().join(format!("maf-chart-export-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let chart = json!({
            "type": "bar", "title": "营收", "categories": ["Q1", "Q2"],
            "series": [{"name": "营收", "values": [3, 5]}]
        });
        let png = root.join("chart.png");
        run_with_root(
            &json!({"chart":chart,"format":"png","path":png}),
            None,
            &root,
        )
        .unwrap();
        assert!(
            std::fs::read(root.join("chart.png"))
                .unwrap()
                .starts_with(b"\x89PNG")
        );

        let option = json!({"xAxis":{"data":["A","B"]},"series":[{"type":"line","data":[1,2]}]});
        let svg = root.join("chart.svg");
        run_with_root(
            &json!({"chart":option,"format":"svg","path":svg}),
            None,
            &root,
        )
        .unwrap();
        assert!(std::fs::read_to_string(svg).unwrap().contains("<svg"));
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn rejects_unknown_format_and_missing_chart() {
        assert!(OutputFormat::parse("jpg").is_err());
        let root = std::env::temp_dir();
        assert!(run_with_root(&json!({"format":"png"}), None, &root).is_err());
    }
}
