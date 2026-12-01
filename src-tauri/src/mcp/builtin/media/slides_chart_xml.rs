//! PowerPoint 兼容的原生图表 XML。ppt-rs 0.2 的 chart 部件存在结构错误,
//! 这里保留其包/关系写出链,仅按 SlideChart 数据重建 chartN.xml。

use std::collections::HashSet;
use std::fmt::Write as _;

use roxmltree::{Document, Node};

use super::{Deck, SlideChart};

const NS_C: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";

fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn series(c: &SlideChart, index: usize, name: &str, values: &[f64], line: bool) -> String {
    let col = (b'B' + index as u8) as char;
    let last = c.categories.len() + 1;
    let mut x = String::new();
    let _ = write!(
        x,
        "<c:ser><c:idx val=\"{index}\"/><c:order val=\"{index}\"/><c:tx><c:strRef><c:f>Sheet1!${col}$1</c:f><c:strCache><c:ptCount val=\"1\"/><c:pt idx=\"0\"><c:v>{}</c:v></c:pt></c:strCache></c:strRef></c:tx>",
        esc(name)
    );
    if line {
        x.push_str("<c:marker><c:symbol val=\"circle\"/></c:marker>");
    }
    let _ = write!(
        x,
        "<c:cat><c:strRef><c:f>Sheet1!$A$2:$A${last}</c:f><c:strCache><c:ptCount val=\"{}\"/>",
        c.categories.len()
    );
    for (i, category) in c.categories.iter().enumerate() {
        let _ = write!(x, "<c:pt idx=\"{i}\"><c:v>{}</c:v></c:pt>", esc(category));
    }
    let _ = write!(
        x,
        "</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:f>Sheet1!${col}$2:${col}${last}</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val=\"{}\"/>",
        values.len()
    );
    for (i, value) in values.iter().enumerate() {
        let _ = write!(x, "<c:pt idx=\"{i}\"><c:v>{value}</c:v></c:pt>");
    }
    x.push_str("</c:numCache></c:numRef></c:val>");
    if line {
        x.push_str("<c:smooth val=\"0\"/>");
    }
    x.push_str("</c:ser>");
    x
}

fn axes(horizontal: bool) -> String {
    let cat_pos = if horizontal { "l" } else { "b" };
    let val_pos = if horizontal { "b" } else { "l" };
    format!(
        "<c:catAx><c:axId val=\"111111111\"/><c:scaling><c:orientation val=\"minMax\"/></c:scaling><c:delete val=\"0\"/><c:axPos val=\"{cat_pos}\"/><c:numFmt formatCode=\"General\" sourceLinked=\"1\"/><c:majorTickMark val=\"out\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"nextTo\"/><c:crossAx val=\"222222222\"/><c:crosses val=\"autoZero\"/><c:auto val=\"1\"/><c:lblAlgn val=\"ctr\"/><c:lblOffset val=\"100\"/><c:noMultiLvlLbl val=\"0\"/></c:catAx><c:valAx><c:axId val=\"222222222\"/><c:scaling><c:orientation val=\"minMax\"/></c:scaling><c:delete val=\"0\"/><c:axPos val=\"{val_pos}\"/><c:majorGridlines/><c:numFmt formatCode=\"General\" sourceLinked=\"1\"/><c:majorTickMark val=\"out\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"nextTo\"/><c:crossAx val=\"111111111\"/><c:crosses val=\"autoZero\"/><c:crossBetween val=\"between\"/></c:valAx>"
    )
}

pub(crate) fn generate(c: &SlideChart, fallback_title: &str) -> String {
    let kind = c.kind.to_ascii_lowercase();
    let (tag, open, close, has_axes, horizontal) = match kind.as_str() {
        "line" | "trend" => (
            "lineChart",
            "<c:grouping val=\"standard\"/><c:varyColors val=\"0\"/>",
            "<c:marker val=\"1\"/><c:smooth val=\"0\"/>",
            true,
            false,
        ),
        "area" => (
            "areaChart",
            "<c:grouping val=\"standard\"/><c:varyColors val=\"0\"/>",
            "",
            true,
            false,
        ),
        "hbar" | "bar-horizontal" => (
            "barChart",
            "<c:barDir val=\"bar\"/><c:grouping val=\"clustered\"/><c:varyColors val=\"0\"/>",
            "<c:gapWidth val=\"150\"/>",
            true,
            true,
        ),
        "stacked" => (
            "barChart",
            "<c:barDir val=\"col\"/><c:grouping val=\"stacked\"/><c:varyColors val=\"0\"/>",
            "<c:gapWidth val=\"150\"/><c:overlap val=\"100\"/>",
            true,
            false,
        ),
        "pie" => ("pieChart", "<c:varyColors val=\"1\"/>", "", false, false),
        "doughnut" | "ring" => (
            "doughnutChart",
            "<c:varyColors val=\"1\"/>",
            "<c:holeSize val=\"50\"/>",
            false,
            false,
        ),
        _ => (
            "barChart",
            "<c:barDir val=\"col\"/><c:grouping val=\"clustered\"/><c:varyColors val=\"0\"/>",
            "<c:gapWidth val=\"150\"/>",
            true,
            false,
        ),
    };
    let title = if c.title.is_empty() {
        fallback_title
    } else {
        &c.title
    };
    let mut x = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><c:chartSpace xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><c:date1904 val=\"0\"/><c:lang val=\"zh-CN\"/><c:roundedCorners val=\"0\"/><c:chart><c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang=\"zh-CN\"/><a:t>",
    );
    x.push_str(&esc(title));
    let _ = write!(
        x,
        "</a:t></a:r></a:p></c:rich></c:tx><c:layout/><c:overlay val=\"0\"/></c:title><c:autoTitleDeleted val=\"0\"/><c:plotArea><c:layout/><c:{tag}>{open}"
    );
    for (i, (name, values)) in c.series.iter().enumerate() {
        x.push_str(&series(c, i, name, values, tag == "lineChart"));
    }
    x.push_str(close);
    if has_axes {
        x.push_str("<c:axId val=\"111111111\"/><c:axId val=\"222222222\"/>");
    }
    let _ = write!(x, "</c:{tag}>");
    if has_axes {
        x.push_str(&axes(horizontal));
    }
    x.push_str("</c:plotArea><c:legend><c:legendPos val=\"r\"/><c:layout/><c:overlay val=\"0\"/></c:legend><c:plotVisOnly val=\"1\"/><c:dispBlanksAs val=\"gap\"/><c:showDLblsOverMax val=\"0\"/></c:chart><c:externalData r:id=\"rId1\"><c:autoUpdate val=\"0\"/></c:externalData></c:chartSpace>");
    x
}

/// 修正 ppt-rs 固定 4:3 画布,并按幻灯片顺序替换损坏的原生 chart 部件。
pub(crate) fn normalize_package(deck: &Deck, bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    use std::io::{Cursor, Read, Write};
    let charts: Vec<(&SlideChart, &str)> = deck
        .slides
        .iter()
        .filter(|s| s.chart_style == super::super::chart::ChartStyle::Native)
        .filter_map(|s| s.chart.as_ref().map(|c| (c, s.title.as_str())))
        .collect();
    let mut src = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut dst = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for i in 0..src.len() {
        let mut entry = src.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().map_err(|e| e.to_string())?.into_owned();
        let chart_index = name
            .strip_prefix("ppt/charts/chart")
            .and_then(|s| s.strip_suffix(".xml"))
            .and_then(|s| s.parse::<usize>().ok())
            .and_then(|i| i.checked_sub(1));
        let chart = chart_index.and_then(|i| charts.get(i));
        let slide_index = name
            .strip_prefix("ppt/slides/slide")
            .and_then(|s| s.strip_suffix(".xml"))
            .and_then(|s| s.parse::<usize>().ok())
            .and_then(|n| n.checked_sub(2))
            .filter(|i| *i < deck.slides.len());
        dst.start_file(&name, opts).map_err(|e| e.to_string())?;
        if name == "ppt/presentation.xml" || chart.is_some() || slide_index.is_some() {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).map_err(|e| e.to_string())?;
            if let Some((chart, title)) = chart {
                xml = generate(chart, title);
            } else if let Some(index) = slide_index {
                xml = super::super::slides_ooxml::normalize_slide(
                    &xml,
                    &deck.slides[index],
                    &deck.theme,
                );
            } else {
                let start = xml.find("<p:sldSz").ok_or("presentation.xml 缺少 sldSz")?;
                let len = xml[start..]
                    .find("/>")
                    .ok_or("presentation.xml 的 sldSz 不良构")?;
                xml.replace_range(
                    start..start + len + 2,
                    &format!(
                        "<p:sldSz cx=\"{}\" cy=\"{}\" type=\"screen16x9\"/>",
                        super::super::slides_theme::SLIDE_W_EMU,
                        super::super::slides_theme::SLIDE_H_EMU
                    ),
                );
            }
            dst.write_all(xml.as_bytes()).map_err(|e| e.to_string())?;
        } else {
            std::io::copy(&mut entry, &mut dst).map_err(|e| e.to_string())?;
        }
    }
    Ok(dst.finish().map_err(|e| e.to_string())?.into_inner())
}

fn child<'a>(node: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    node.children().find(|n| n.has_tag_name((NS_C, name)))
}

/// 校验 PowerPoint 必需且最易被 ppt-rs 写坏的图表结构。
pub(crate) fn validate(xml: &str) -> Vec<String> {
    let mut errors = Vec::new();
    let Ok(doc) = Document::parse(xml) else {
        return vec!["图表 XML 不良构".into()];
    };
    let Some(plot) = doc
        .descendants()
        .find(|n| n.has_tag_name((NS_C, "plotArea")))
    else {
        return vec!["缺少 plotArea".into()];
    };
    let kinds = [
        "barChart",
        "lineChart",
        "areaChart",
        "pieChart",
        "doughnutChart",
    ];
    let Some(kind) = plot
        .children()
        .find(|n| kinds.contains(&n.tag_name().name()) && n.tag_name().namespace() == Some(NS_C))
    else {
        return vec!["缺少受支持的图表类型".into()];
    };
    let tag = kind.tag_name().name();
    if let Some(group) = child(kind, "grouping").and_then(|n| n.attribute("val")) {
        let valid = match tag {
            "barChart" => ["clustered", "stacked", "percentStacked"].contains(&group),
            _ => ["standard", "stacked", "percentStacked"].contains(&group),
        };
        if !valid {
            errors.push(format!("{tag} 的 grouping={group} 非法"));
        }
    }
    for ser in kind.children().filter(|n| n.has_tag_name((NS_C, "ser"))) {
        if child(ser, "tx").is_none() || child(ser, "title").is_some() {
            errors.push("系列必须直接持有 tx,且不能使用 title 包装".into());
        }
        for part in ["cat", "val"] {
            let Some(data) = child(ser, part) else {
                errors.push(format!("系列缺少 {part}"));
                continue;
            };
            let mut ids = HashSet::new();
            let mut count = 0;
            for pt in data.descendants().filter(|n| n.has_tag_name((NS_C, "pt"))) {
                count += 1;
                if !pt
                    .attribute("idx")
                    .is_some_and(|v| ids.insert(v.to_string()))
                {
                    errors.push(format!("系列 {part} 缓存存在重复或缺失 idx"));
                }
            }
            let declared = data
                .descendants()
                .find(|n| n.has_tag_name((NS_C, "ptCount")))
                .and_then(|n| n.attribute("val"))
                .and_then(|v| v.parse::<usize>().ok());
            if declared != Some(count) {
                errors.push(format!("系列 {part} 的 ptCount 与点数不一致"));
            }
        }
    }
    if matches!(tag, "barChart" | "lineChart" | "areaChart")
        && (kind
            .children()
            .filter(|n| n.has_tag_name((NS_C, "axId")))
            .count()
            != 2
            || child(plot, "catAx").is_none()
            || child(plot, "valAx").is_none())
    {
        errors.push("坐标轴必须是 plotArea 子元素,图表类型引用两个 axId".into());
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    fn chart() -> SlideChart {
        SlideChart {
            kind: "line".into(),
            title: String::new(),
            categories: vec!["一".into(), "二".into()],
            series: vec![("营收".into(), vec![1.0, 2.0])],
            unit: String::new(),
            source: String::new(),
        }
    }
    #[test]
    fn emits_and_validates_powerpoint_chart_structure() {
        let xml = generate(&chart(), "趋势");
        let parsed = Document::parse(&xml);
        assert!(parsed.is_ok(), "{:?}\n{xml}", parsed.err());
        assert!(validate(&xml).is_empty(), "{:?}", validate(&xml));
        assert!(xml.contains("<c:ptCount val=\"2\"/><c:pt idx=\"0\">"));
        assert!(xml.contains("<c:pt idx=\"1\"><c:v>2</c:v>"));
        assert!(!xml.contains("grouping val=\"lineMarkers\""));
        assert!(
            validate(&xml.replace("grouping val=\"standard\"", "grouping val=\"lineMarkers\""))
                .iter()
                .any(|e| e.contains("grouping"))
        );
        assert!(
            validate(&xml.replace(
                "<c:pt idx=\"1\"><c:v>2</c:v>",
                "<c:pt idx=\"0\"><c:v>2</c:v>"
            ))
            .iter()
            .any(|e| e.contains("idx"))
        );
    }
}
