//! 幻灯片渲染层:主题、页眉页脚、表格/图表/指标卡版式与 pptx 写盘。
//!
//! 与 `slides.rs` 的分工:上者只做参数解析与回退大纲,这里只依赖已解析的
//! [`Deck`] 产出 `.pptx`,便于单独调整视觉而不碰解析逻辑。

use serde_json::json;
use std::path::{Path, PathBuf};

use super::slides::{Deck, Layout, SlideChart, file_name};
use super::slides_chrome::{cards_shapes, chrome, kpi_shapes, table_of, theme_of};
use super::slides_theme as token;

/// 光栅图(chart raster / diagram)先落临时文件再交给 ppt-rs 按路径引用;
/// build 完成后统一清理。返回临时文件路径并登记到 `bag`。
fn write_temp_png(deck: &Deck, bag: &mut Vec<PathBuf>, bytes: &[u8]) -> Result<PathBuf, String> {
    let dir = deck.target.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(dir).map_err(|e| format!("创建图片目录失败: {e}"))?;
    let p = dir.join(format!(
        ".slides-img-{}-{}.png",
        std::process::id(),
        bag.len()
    ));
    std::fs::write(&p, bytes).map_err(|e| format!("写入临时图片失败: {e}"))?;
    bag.push(p.clone());
    Ok(p)
}
fn text_box(text: &str, y: f64, background: &str) -> ppt_rs::generator::Shape {
    use ppt_rs::generator::{Shape, ShapeFill, ShapeType};
    use ppt_rs::prelude::inches;
    Shape::new(
        ShapeType::Rectangle,
        inches(1.65),
        inches(y),
        inches(10.0),
        inches(0.6),
    )
    .with_fill(ShapeFill::new(background).with_transparency(100))
    .with_text(text)
}
fn fit_image(
    mut image: ppt_rs::Image,
    x: f64,
    y: f64,
    max_w: f64,
    max_h: f64,
) -> Result<ppt_rs::Image, String> {
    use ppt_rs::prelude::inches;
    if max_w <= 0.0 || max_h <= 0.0 || image.width == 0 || image.height == 0 {
        return Err("图片可用区域或原始尺寸无效".into());
    }
    let scale = (inches(max_w) as f64 / image.width as f64)
        .min(inches(max_h) as f64 / image.height as f64)
        .min(1.0);
    image.width = ((image.width as f64 * scale).round() as u32).max(1);
    image.height = ((image.height as f64 * scale).round() as u32).max(1);
    let left = inches(x) + (inches(max_w) - image.width) / 2;
    let top = inches(y) + (inches(max_h) - image.height) / 2;
    Ok(image.position(left, top))
}
fn stacked_image(
    image: ppt_rs::Image,
    slide: &super::slides::Slide,
) -> Result<ppt_rs::Image, String> {
    let used: usize = slide
        .bullets
        .iter()
        .map(|b| super::slides_preflight::lines_of(b, slide.body_pt))
        .sum();
    let mut y = token::CONTENT_TOP_IN
        + used as f64 * slide.body_pt as f64 / token::PT_PER_IN * token::LINE_SPACING
        + 0.15;
    if let Some(t) = &slide.table {
        let rows = t.rows.len() + usize::from(!t.header.is_empty());
        y = y.max(
            token::TABLE_Y_EMU as f64 / 914_400.0 + rows as f64 * 400_000.0 / 914_400.0 + 0.15,
        );
    }
    let max_h = token::CONTENT_BOTTOM_IN - y;
    fit_image(image, 0.5, y, 9.0, max_h.min(token::DIAGRAM_H_IN))
        .map_err(|e| format!("第 {} 页图文区域溢出:{e}", slide.title))
}

fn chart_of(c: &SlideChart, fallback_title: &str) -> Result<ppt_rs::generator::Chart, String> {
    use ppt_rs::generator::{ChartBuilder, ChartSeries, ChartType};
    use ppt_rs::prelude::inches;

    let kind = match c.kind.to_ascii_lowercase().as_str() {
        "line" | "trend" => ChartType::LineMarkers,
        "pie" => ChartType::Pie,
        "doughnut" | "ring" => ChartType::Doughnut,
        "area" => ChartType::Area,
        "hbar" | "bar-horizontal" => ChartType::BarHorizontal,
        "stacked" => ChartType::BarStacked,
        _ => ChartType::Bar,
    };
    let cats: Vec<&str> = c.categories.iter().map(String::as_str).collect();
    let title = if c.title.is_empty() {
        fallback_title
    } else {
        &c.title
    };
    let mut builder = ChartBuilder::new(title, kind)
        .position(inches(token::CHART_X_IN), inches(token::CHART_Y_IN))
        .size(inches(token::CHART_W_IN), inches(token::CHART_H_IN))
        .categories(cats);
    for (name, values) in &c.series {
        builder = builder.add_series(ChartSeries::new(name, values.clone()));
    }
    builder.build().map_err(|e| format!("图表生成失败: {e}"))
}

pub(super) fn build_and_write(deck: &Deck, session_id: Option<&str>) -> Result<String, String> {
    use ppt_rs::generator::SlideLayout;

    let mut pres = ppt_rs::Presentation::with_title(&deck.title).with_theme(theme_of(&deck.theme));
    // 封面:居中大标题 + 可选副标题 + 顶部色条
    let colors = token::colors(&deck.theme);
    let mut cover = ppt_rs::SlideContent::new(&deck.title)
        .layout(SlideLayout::CenteredTitle)
        .title_size(token::COVER_TITLE_PT)
        .content_size(token::COVER_SUB_PT)
        .with_shapes(chrome(deck, None));
    if let Some(sub) = &deck.subtitle {
        cover = cover.add_shape(text_box(sub, 4.65, &colors.background));
    }
    cover = cover.title_color(&colors.title).content_color(&colors.text);
    pres = pres.add_slide(cover);

    let accent = token::accent(&deck.theme);
    // 光栅图临时文件:build 读取后统一删除
    let mut temp_imgs: Vec<PathBuf> = Vec::new();
    for (i, s) in deck.slides.iter().enumerate() {
        let page = i + 2;
        let mut sc = match s.layout {
            Layout::Section => ppt_rs::SlideContent::new(&s.title)
                .layout(SlideLayout::SectionHeader)
                .title_size(token::SECTION_TITLE_PT),
            Layout::Closing => ppt_rs::SlideContent::new(if s.title.trim().is_empty() {
                "谢谢"
            } else {
                s.title.as_str()
            })
            .layout(SlideLayout::CenteredTitle)
            .title_size(token::CLOSING_TITLE_PT),
            Layout::TwoCol => ppt_rs::SlideContent::new(&s.title)
                .layout(SlideLayout::TwoColumn)
                .title_size(token::TITLE_PT)
                .content_size(16),
            Layout::Kpi => ppt_rs::SlideContent::new(&s.title)
                .layout(SlideLayout::TitleOnly)
                .title_size(token::TITLE_PT),
            Layout::Chart => ppt_rs::SlideContent::new(&s.title)
                .layout(SlideLayout::TitleOnly)
                .title_size(token::TITLE_PT),
            Layout::Table => ppt_rs::SlideContent::new(&s.title)
                .layout(SlideLayout::TitleAndContent)
                .title_size(token::TITLE_PT)
                .content_size(14),
            Layout::ImageRight => ppt_rs::SlideContent::new(&s.title)
                .layout(SlideLayout::TitleAndContent)
                .title_size(token::TITLE_PT)
                .content_size(17),
            // 结构图页:与图文页同版心,图示 PNG 在后续插图阶段写入
            Layout::Diagram => ppt_rs::SlideContent::new(&s.title)
                .layout(SlideLayout::TitleAndContent)
                .title_size(token::TITLE_PT)
                .content_size(17),
            Layout::Bullets => ppt_rs::SlideContent::new(&s.title)
                .layout(SlideLayout::TitleAndContent)
                .title_size(token::TITLE_PT)
                .content_size(18),
            // 卡片页:标题栏 + 2×N 卡片网格
            Layout::Cards => ppt_rs::SlideContent::new(&s.title)
                .layout(SlideLayout::TitleOnly)
                .title_size(token::TITLE_PT),
            // 引用页:引文即主标题,出处作副行
            Layout::Quote => {
                let text = s
                    .quote
                    .as_ref()
                    .map(|q| q.text.as_str())
                    .unwrap_or(s.title.as_str());
                ppt_rs::SlideContent::new(text)
                    .layout(SlideLayout::CenteredTitle)
                    .title_size(token::CLOSING_TITLE_PT)
                    .content_size(16)
            }
        };
        let colors = token::colors(&deck.theme);
        sc = sc
            .title_color(&colors.title)
            .content_color(&colors.text)
            .content_size(s.body_pt);
        // 指标卡 / 图表页:把要点降为讲稿,避免文字压图
        let mut extra_notes = String::new();
        if matches!(
            s.layout,
            Layout::Kpi | Layout::Chart | Layout::Cards | Layout::Quote
        ) {
            if !s.bullets.is_empty() {
                extra_notes = s.bullets.join("\n");
            }
            if s.layout == Layout::Quote {
                if !s.title.trim().is_empty() {
                    extra_notes = format!("{}\n{}", s.title, extra_notes).trim().to_string();
                }
                if let Some(q) = &s.quote
                    && !q.source.is_empty()
                {
                    sc = sc.add_shape(text_box(&q.source, 4.65, &colors.background));
                }
            }
            if s.layout == Layout::Cards && !s.cards.is_empty() {
                sc = sc.with_shapes(cards_shapes(&s.cards, &accent));
            }
            if !s.kpis.is_empty() {
                sc = sc.with_shapes(kpi_shapes(&s.kpis, &accent));
            }
            if let Some(c) = &s.chart {
                let footnote = if s.chart_style == super::chart::ChartStyle::Raster {
                    s.raster_chart.as_ref().and_then(|spec| spec.footnote())
                } else {
                    super::chart::footnote(&c.unit, &c.source)
                };
                // raster:用 charts-rs 出 PNG 插图;native:ppt-rs 原生图表(默认,兼容旧输出)
                if s.chart_style == super::chart::ChartStyle::Raster {
                    let spec = s
                        .raster_chart
                        .as_ref()
                        .ok_or("chart_style=raster 但缺少有效图表数据")?;
                    let png = spec.render_png()?;
                    let p = write_temp_png(deck, &mut temp_imgs, &png)?;
                    let image = fit_image(
                        ppt_rs::Image::from_path(&p)?,
                        token::CHART_X_IN,
                        token::CHART_Y_IN,
                        token::CHART_W_IN,
                        token::CHART_H_IN,
                    )?;
                    sc = sc.add_image(image);
                } else {
                    sc = sc.add_chart(chart_of(c, &s.title)?);
                }
                if let Some(text) = footnote {
                    use ppt_rs::generator::{Shape, ShapeFill, ShapeType};
                    use ppt_rs::prelude::inches;
                    sc = sc.add_shape(
                        Shape::new(
                            ShapeType::Rectangle,
                            inches(token::MARGIN_X_IN),
                            inches(token::FOOTNOTE_Y_IN),
                            inches(token::CONTENT_W_IN),
                            inches(token::FOOTER_ROW_H_IN),
                        )
                        .with_fill(ShapeFill::new(&colors.background).with_transparency(92))
                        .with_text(&text),
                    );
                }
            }
        } else {
            for b in &s.bullets {
                // 「- 」前缀 = 二级要点,便于一页承载更多信息
                if let Some(sub) = b.strip_prefix("- ") {
                    sc = sc.add_sub_bullet(sub);
                } else {
                    sc = sc.add_bullet(b);
                }
            }
        }
        if let Some(t) = &s.table {
            sc = sc.table(table_of(t));
        }
        if let Some(img) = &s.image {
            let path = crate::fs::paths::resolve(&deck.root, img, true)?;
            let image = ppt_rs::Image::from_path(&path)?;
            let image = if s.layout == Layout::ImageRight {
                fit_image(
                    image,
                    token::IMAGE_RIGHT_X_IN,
                    token::CONTENT_TOP_IN,
                    token::IMAGE_RIGHT_W_IN,
                    token::IMAGE_RIGHT_H_IN,
                )?
            } else {
                stacked_image(image, s)?
            };
            sc = sc.add_image(image);
        } else if s.table.is_some() {
            sc.layout_stacked_content();
        }
        // 结构图按剩余版心等比缩放并显式定位,避免 ppt-rs 默认尺寸越界。
        if let Some(spec) = &s.diagram {
            let png = spec.render_png()?;
            let p = write_temp_png(deck, &mut temp_imgs, &png)?;
            let image = ppt_rs::Image::from_path(&p)?;
            let image = if s.layout == Layout::ImageRight {
                fit_image(
                    image,
                    token::IMAGE_RIGHT_X_IN,
                    token::CONTENT_TOP_IN,
                    token::IMAGE_RIGHT_W_IN,
                    token::IMAGE_RIGHT_H_IN,
                )?
            } else {
                stacked_image(image, s)?
            };
            sc = sc.add_image(image);
        }
        let mut note_parts = Vec::new();
        if let Some(n) = &s.notes {
            note_parts.push(n.as_str());
        }
        if !extra_notes.is_empty() {
            note_parts.push(extra_notes.as_str());
        }
        if let Some(n) = &s.formula_note {
            note_parts.push(n.as_str());
        }
        let notes = if note_parts.is_empty() {
            None
        } else {
            Some(note_parts.join("\n"))
        };
        if let Some(n) = notes {
            sc = sc.notes(&n);
        }
        sc = sc.with_shapes(chrome(deck, Some(page)));
        pres = pres.add_slide(sc);
    }
    let built = pres
        .build()
        .map_err(|e| format!("生成 pptx 失败:{e}"))
        .and_then(|bytes| super::slides::chart_xml::normalize_package(deck, bytes));
    // build 已把图片字节读入包内,无论成功与否均清理临时文件。
    for p in &temp_imgs {
        let _ = std::fs::remove_file(p);
    }
    write_validated(deck, session_id, &built?)
}

/// 先校验完整 OOXML 包再写盘;任何校验错误都不会产生“成功”的 pptx。
pub(super) fn write_validated(
    deck: &Deck,
    session_id: Option<&str>,
    bytes: &[u8],
) -> Result<String, String> {
    let validation = super::slides_validate::validate_pptx(bytes)
        .map_err(|errs| format!("OOXML 包/边界校验失败:{}", errs.join(";")))?;
    std::fs::write(&deck.target, bytes).map_err(|e| format!("写入 pptx 失败: {e}"))?;

    let rel = crate::fs::paths::rel_of(&deck.root, &deck.target)
        .unwrap_or_else(|_| deck.target.display().to_string().replace('\\', "/"));
    let (note, ok) = crate::deliverables::present(
        session_id,
        &json!({ "path": rel, "kind": "slides", "name": file_name(&deck.target, "pptx") }),
    );
    if !ok {
        log::warn!("登记演示文稿产物失败: {note}");
    }
    Ok(format!(
        "已生成演示文稿:{rel}(共 {} 页含封面,{} KB,OOXML 包/可见内容/边界校验通过){}",
        validation.slide_count,
        bytes.len() / 1024,
        if ok { ",已登记产物" } else { "" }
    ))
}
