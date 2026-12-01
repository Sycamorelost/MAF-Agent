//! 修正 ppt-rs 的 4:3 正文几何与 Shape 自动字号,保持 16:9 版心一致。

use super::slides::{Layout, Slide};
use super::slides_theme as token;

const EMU_PER_IN: f64 = 914_400.0;

fn emu(inches: f64) -> u32 {
    (inches * EMU_PER_IN).round() as u32
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn set_attr(xml: &mut String, from: usize, tag: &str, attr: &str, value: &str) {
    let Some(start) = xml[from..].find(tag).map(|p| from + p) else {
        return;
    };
    let Some(end) = xml[start..].find('>').map(|p| start + p) else {
        return;
    };
    let needle = format!("{attr}=\"");
    let Some(value_start) = xml[start..end]
        .find(&needle)
        .map(|p| start + p + needle.len())
    else {
        return;
    };
    let Some(value_end) = xml[value_start..end].find('"').map(|p| value_start + p) else {
        return;
    };
    xml.replace_range(value_start..value_end, value);
}

fn style_run(shape: &mut String, pt: u32, color: &str) {
    let mut from = 0;
    while let Some(start) = shape[from..].find("<a:rPr").map(|p| from + p) {
        set_attr(shape, start, "<a:rPr", "sz", &(pt * 100).to_string());
        set_attr(shape, start, "<a:srgbClr", "val", color);
        from = start + 5;
    }
}

fn set_body_geometry(shape: &mut String, x: f64, width: f64) {
    let Some(start) = shape.find("<a:xfrm>") else {
        return;
    };
    let Some(end) = shape[start..].find("</a:xfrm>").map(|p| start + p + 9) else {
        return;
    };
    let height = token::CONTENT_BOTTOM_IN - token::CONTENT_TOP_IN;
    shape.replace_range(
        start..end,
        &format!(
            "<a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm>",
            emu(x),
            emu(token::CONTENT_TOP_IN),
            emu(width),
            emu(height)
        ),
    );
    *shape = shape.replace(
        "<a:bodyPr/>",
        "<a:bodyPr wrap=\"square\"><a:normAutofit/></a:bodyPr>",
    );
}

fn normalize_body(shape: &mut String, slide: &Slide, color: &str) {
    let complex = slide.table.is_some() || slide.diagram.is_some();
    let name = if shape.contains("name=\"Content\"") {
        "Content"
    } else if shape.contains("name=\"Left Content\"") {
        "Left Content"
    } else if shape.contains("name=\"Right Content\"") {
        "Right Content"
    } else {
        return;
    };
    if name == "Content" {
        if complex || (slide.layout == Layout::Bullets && slide.image.is_some()) {
            return;
        }
        let width = if slide.layout == Layout::ImageRight {
            token::IMAGE_RIGHT_X_IN - token::MARGIN_X_IN - 0.15
        } else {
            token::CONTENT_W_IN
        };
        set_body_geometry(shape, token::MARGIN_X_IN, width);
    } else {
        if slide.layout != Layout::TwoCol || complex || slide.image.is_some() {
            return;
        }
        let width = (token::CONTENT_W_IN - token::KPI_GAP_IN) / 2.0;
        let x = if name == "Left Content" {
            token::MARGIN_X_IN
        } else {
            token::MARGIN_X_IN + width + token::KPI_GAP_IN
        };
        set_body_geometry(shape, x, width);
    }
    style_run(shape, slide.body_pt, color);
}

fn styled_card_text(shape: &mut String, slide: &Slide, color: &str) {
    if slide.layout != Layout::Cards {
        return;
    }
    for card in &slide.cards {
        for (text, pt, height) in [(&card.title, 18, 0.5), (&card.text, 14, 1.1)] {
            if !text.is_empty()
                && shape.contains(&format!("<a:t>{}</a:t>", escaped(text)))
                && shape.contains(&format!("cy=\"{}\"", emu(height)))
            {
                style_run(shape, pt, color);
            }
        }
    }
}

fn styled_kpi_text(shape: &mut String, slide: &Slide, color: &str) {
    if slide.layout != Layout::Kpi {
        return;
    }
    for kpi in &slide.kpis {
        if !kpi.label.is_empty()
            && shape.contains(&format!("<a:t>{}</a:t>", escaped(&kpi.label)))
            && shape.contains(&format!("cy=\"{}\"", emu(0.75)))
        {
            style_run(shape, 16, color);
        }
    }
}

pub(super) fn normalize_slide(xml: &str, slide: &Slide, theme: &str) -> String {
    let colors = token::colors(theme);
    xml.split_inclusive("</p:sp>")
        .map(|part| {
            let mut shape = part.to_string();
            if shape.contains("name=\"Title\"") {
                let pt = match slide.layout {
                    Layout::Section => token::SECTION_TITLE_PT,
                    Layout::Closing | Layout::Quote => token::CLOSING_TITLE_PT,
                    _ => token::TITLE_PT,
                };
                style_run(&mut shape, pt, &colors.title);
            } else {
                normalize_body(&mut shape, slide, &colors.text);
                styled_card_text(&mut shape, slide, &colors.text);
                styled_kpi_text(&mut shape, slide, &colors.text);
            }
            shape
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::builtin::media::chart::ChartStyle;
    use crate::mcp::builtin::media::slides::Card;

    fn slide(layout: Layout) -> Slide {
        Slide {
            title: "测试".into(),
            bullets: vec!["正文".into()],
            image: None,
            notes: None,
            layout,
            table: None,
            kpis: vec![],
            chart: None,
            chart_style: ChartStyle::Native,
            raster_chart: None,
            diagram: None,
            cards: vec![],
            quote: None,
            formula_note: None,
            body_pt: 14,
        }
    }

    #[test]
    fn normalizes_body_to_wide_safe_canvas() {
        let xml = "<p:sp><p:cNvPr name=\"Content\"/><p:spPr><a:xfrm><a:off x=\"457200\" y=\"1600200\"/><a:ext cx=\"8230200\" cy=\"4572000\"/></a:xfrm></p:spPr><p:txBody><a:bodyPr/><a:p><a:r><a:rPr sz=\"14\"><a:solidFill><a:srgbClr val=\"212121\"/></a:solidFill></a:rPr><a:t>正文</a:t></a:r></a:p></p:txBody></p:sp>";
        let out = normalize_slide(xml, &slide(Layout::Bullets), "corporate");
        assert!(out.contains("x=\"548640\" y=\"1417320\""));
        assert!(out.contains("cx=\"11064240\" cy=\"4343400\""));
        assert!(out.contains("<a:normAutofit/>"));
        assert!(out.contains("sz=\"1400\""));
    }

    #[test]
    fn card_body_never_uses_short_text_autosize() {
        let mut s = slide(Layout::Cards);
        s.cards = vec![Card {
            title: "标题".into(),
            text: "正文".into(),
        }];
        let shape = |text: &str, h: u32| {
            format!(
                "<p:sp><a:xfrm><a:ext cx=\"100\" cy=\"{h}\"/></a:xfrm><a:rPr sz=\"5634\"><a:solidFill><a:srgbClr val=\"000000\"/></a:solidFill></a:rPr><a:t>{text}</a:t></p:sp>"
            )
        };
        let xml = format!("{}{}", shape("标题", emu(0.5)), shape("正文", emu(1.1)));
        let out = normalize_slide(&xml, &s, "corporate");
        assert!(out.contains("sz=\"1800\""));
        assert!(out.contains("sz=\"1400\""));
        assert!(!out.contains("sz=\"5634\""));
        assert_eq!(out.matches("val=\"212121\"").count(), 2);
    }
}
