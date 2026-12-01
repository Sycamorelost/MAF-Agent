use super::*;

fn ws() -> PathBuf {
    let p = std::env::temp_dir().join(format!("maf-slides-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn deck_in(root: &Path) -> Deck {
    Deck {
        title: "季度复盘".into(),
        subtitle: Some("2026 Q3".into()),
        theme: "corporate".into(),
        root: root.to_path_buf(),
        target: root.join("deck.pptx"),
        slides: vec![
            Slide {
                title: "营收概览".into(),
                bullets: vec!["营收同比 +12%".into(), "成本下降 3%".into()],
                image: None,
                notes: Some("先讲大盘".into()),
                layout: Layout::Bullets,
                table: None,
                kpis: Vec::new(),
                chart: None,
                chart_style: ChartStyle::Native,
                raster_chart: None,
                diagram: None,
                cards: Vec::new(),
                quote: None,
                formula_note: None,
                body_pt: 18,
            },
            Slide {
                title: "下一步".into(),
                bullets: vec!["推进交付".into()],
                image: None,
                notes: None,
                layout: Layout::Bullets,
                table: None,
                kpis: Vec::new(),
                chart: None,
                chart_style: ChartStyle::Native,
                raster_chart: None,
                diagram: None,
                cards: Vec::new(),
                quote: None,
                formula_note: None,
                body_pt: 18,
            },
        ],
        template: None,
        warnings: Vec::new(),
        diagnostics: Vec::new(),
        page_split: Vec::new(),
    }
}
#[test]
fn parses_kpi_and_chart() {
    let root = ws();
    let args = json!({
        "title": "经营看板",
        "path": root.join("k.pptx").to_string_lossy(),
        "slides": [
            {
                "title": "核心指标",
                "layout": "kpi",
                "kpis": [
                    { "value": "1.2 亿", "label": "营业收入" },
                    { "value": "+18%", "label": "同比增长" }
                ]
            },
            {
                "title": "月度趋势",
                "layout": "chart",
                "chart": {
                    "type": "line",
                    "categories": ["1月", "2月", "3月"],
                    "series": [{ "name": "营收", "values": [10, 12, 15] }]
                }
            }
        ]
    });
    let deck = parse_args(&args, None).unwrap();
    assert_eq!(deck.slides[0].layout, Layout::Kpi);
    assert_eq!(deck.slides[0].kpis.len(), 2);
    assert_eq!(deck.slides[1].layout, Layout::Chart);
    let c = deck.slides[1].chart.as_ref().unwrap();
    assert_eq!(c.categories.len(), 3);
    assert_eq!(c.series[0].1, vec![10.0, 12.0, 15.0]);
    build_and_write(&deck, None).unwrap();
    // 图表页与指标卡页都能正常出包
    let text = crate::fs::formats::pptx_text(&deck.target).unwrap();
    assert!(text.contains("核心指标"), "读回内容: {text}");
}
#[test]
fn applies_template_theme_and_returns_warnings() {
    let root = ws();
    let args = json!({
        "title": "论文答辩",
        "path": root.join("d.pptx").to_string_lossy(),
        "template": "defense",
        "slides": [
            { "title": "研究背景", "bullets": ["问题一"] },
            { "title": "方法", "bullets": ["方案"] }
        ]
    });
    let deck = parse_args(&args, None).unwrap();
    assert_eq!(deck.theme, "academic");
    assert_eq!(deck.template.unwrap().id, "defense");
    assert!(deck.warnings.iter().any(|w| w.contains("页数")));
    assert!(deck.warnings.iter().any(|w| w.contains("图表")));
}
#[test]
fn explicit_theme_overrides_template() {
    let root = ws();
    let args = json!({
        "title": "组会",
        "path": root.join("g.pptx").to_string_lossy(),
        "template": "group-meeting",
        "theme": "dark",
        "slides": [{ "title": "进展", "bullets": ["完成 A"] }]
    });
    assert_eq!(parse_args(&args, None).unwrap().theme, "dark");
}
#[test]
fn parses_layout_and_table() {
    let root = ws();
    let args = json!({
        "title": "数据看板",
        "path": root.join("t.pptx").to_string_lossy(),
        "slides": [{
            "title": "指标",
            "layout": "table",
            "table": { "headers": ["指标", "值"], "rows": [["营收", "120"]] }
        }]
    });
    let deck = parse_args(&args, None).unwrap();
    assert_eq!(deck.slides[0].layout, Layout::Table);
    let t = deck.slides[0].table.as_ref().unwrap();
    assert_eq!(t.header, vec!["指标".to_string(), "值".to_string()]);
    assert_eq!(t.rows[0], vec!["营收".to_string(), "120".to_string()]);
    // 版式与表格都能正常出包
    build_and_write(&deck, None).unwrap();
    let text = crate::fs::formats::pptx_text(&deck.target).unwrap();
    assert!(text.contains("营收"), "读回内容: {text}");
}
#[test]
fn build_deck_roundtrips_text() {
    let root = ws();
    let deck = deck_in(&root);
    build_and_write(&deck, None).unwrap();
    let text = crate::fs::formats::pptx_text(&deck.target).unwrap();
    assert!(text.contains("营收概览"), "读回内容: {text}");
    assert!(text.contains("营收同比 +12%"));
    assert!(text.contains("下一步"));
}
#[test]
fn outline_contains_titles_and_bullets() {
    let root = ws();
    let md = outline_markdown(&deck_in(&root));
    assert!(md.contains("# 季度复盘"));
    assert!(md.contains("## 营收概览"));
    assert!(md.contains("- 成本下降 3%"));
}
#[test]
fn rejects_too_many_slides_and_bad_title() {
    let root = ws();
    let too_many = json!({
        "title": "x",
        "path": root.join("x.pptx").to_string_lossy(),
        "slides": (0..31).map(|i| json!({"title": format!("p{i}")})).collect::<Vec<_>>()
    });
    assert!(parse_args(&too_many, None).is_err());
    let empty_title = json!({"title": "  ", "slides": [{"title": "a"}]});
    assert!(parse_args(&empty_title, None).is_err());
}
#[test]
fn invalid_ooxml_is_never_written_as_success() {
    let root = ws();
    let deck = deck_in(&root);
    let err = super::super::slides_render::write_validated(&deck, None, b"not a pptx").unwrap_err();
    assert!(err.contains("OOXML"));
    assert!(!deck.target.exists(), "校验失败不得留下 pptx");
}
#[test]
fn rejects_overflow_instead_of_truncating_content() {
    let long = "长".repeat(4001);
    let cases = vec![
        json!({"title": "x", "slides": [{"title": "x", "bullets": [long]}]}),
        json!({"title": "x", "slides": [{"title": "x", "bullets": (0..11).map(|i| i.to_string()).collect::<Vec<_>>() }]}),
        json!({"title": "x", "slides": [{"title": "x", "layout": "table", "table": {"headers": (0..9).map(|i| i.to_string()).collect::<Vec<_>>(), "rows": [["x"]] }}]}),
        json!({"title": "x", "slides": [{"title": "x", "layout": "chart", "chart": {"categories": ["a", "b"], "series": [{"name": "s", "values": [1]}] }}]}),
        json!({"title": "x", "slides": [{"title": "x", "cards": (0..5).map(|i| json!({"title": i.to_string()})).collect::<Vec<_>>() }]}),
    ];
    for args in cases {
        assert!(
            parse_args(&args, None).is_err(),
            "超限输入应明确失败: {args}"
        );
    }
}

#[test]
fn non_bullets_combined_overflow_is_a_diagnostic() {
    let root = ws();
    let mut slide = deck_in(&root).slides.remove(0);
    slide.layout = Layout::Table;
    slide.table = Some(SlideTable {
        header: vec!["项目".into(), "结果".into()],
        rows: (0..10)
            .map(|i| vec![i.to_string(), "完成".into()])
            .collect(),
    });
    slide.bullets = vec!["表格后的补充说明".into()];
    let (_, report) = super::super::slides_preflight::run(&[slide], "corporate");
    assert!(report.diagnostics.iter().any(|e| e.contains("不可拆")));
}

#[test]
fn pagination_cap_includes_cover() {
    let root = ws();
    let slides = vec![deck_in(&root).slides.remove(0); 61];
    let (_, report) = super::super::slides_preflight::run(&slides, "corporate");
    assert!(report.diagnostics.iter().any(|e| e.contains("61 页上限")));
}

#[tokio::test]
async fn blocking_diagnostics_return_false_and_markdown() {
    let root = ws();
    let target = root.join("blocked.pptx");
    let args = json!({
        "title": "阻断回退", "path": target.to_string_lossy(),
        "slides": [{"title": "表格", "layout": "table", "bullets": ["溢出说明"],
            "table": {"headers": ["项目"], "rows": (0..10).map(|i| vec![i.to_string()]).collect::<Vec<_>>() }}]
    });
    let (message, ok) = exec(&args, None).await;
    assert!(!ok && message.contains("回退"));
    assert!(!target.exists());
    assert!(root.join("blocked.md").exists());
}

#[test]
fn real_full_deck_has_expected_ooxml_content_relationships_and_bounds() {
    use std::collections::HashMap;
    use std::io::{Cursor, Read};

    let root = ws();
    let image_path = root.join("wide.png");
    image::RgbImage::from_pixel(1200, 700, image::Rgb([30, 90, 160]))
        .save(&image_path)
        .unwrap();
    let long = format!("长要点起点🙂{}长要点终点", "续页内容".repeat(500));
    let args = json!({
        "title": "全版式验收",
        "subtitle": "真实 OOXML 解包",
        "path": std::env::var_os("MYAGENT_PPT_QA").map(PathBuf::from).unwrap_or_else(|| root.join("full.pptx")).to_string_lossy(),
        "slides": [
            {"title": "目录", "bullets": ["经营回顾", "数据分析", "行动计划"]},
            {"title": "长要点", "bullets": [long]},
            {"title": "月度趋势", "layout": "chart", "chart": {"type": "line", "categories": ["一月", "二月"], "series": [{"name": "营收", "values": [10, 12]}], "unit": "项", "source": "发布门禁"}},
            {"title": "核心指标", "layout": "kpi", "kpis": [{"value": "804", "label": "Rust 测试通过项（0 失败 4 忽略）"}]},
            {"title": "明细表", "layout": "table", "table": {"headers": ["指标", "结果"], "rows": (0..9).map(|i| vec![format!("指标 {i}"), "增长".into()]).collect::<Vec<_>>() }},
            {"title": "阅读卡片", "layout": "cards", "cards": (0..4).map(|i| json!({"title": format!("卡片 {i}"), "text": "卡片正文内容"})).collect::<Vec<_>>() },
            {"title": "现场图片", "layout": "image-right", "bullets": ["图片应完整等比缩放"], "image": image_path.to_string_lossy()},
            {"title": "谢谢", "layout": "closing"}
        ]
    });
    let mut deck = parse_args(&args, None).unwrap();
    let original = deck.slides[1].bullets.concat();
    let (slides, report) = super::super::slides_preflight::run(&deck.slides, &deck.theme);
    assert!(
        report.diagnostics.is_empty(),
        "预检: {:?}",
        report.diagnostics
    );
    assert!(report.page_split.iter().any(|(page, _)| *page == 2));
    deck.slides = slides;
    assert_eq!(
        deck.slides
            .iter()
            .filter(|s| s.title.starts_with("长要点"))
            .flat_map(|s| &s.bullets)
            .cloned()
            .collect::<String>(),
        original
    );
    let receipt = build_and_write(&deck, None).unwrap();
    assert!(receipt.contains("校验通过"));

    let bytes = std::fs::read(&deck.target).unwrap();
    let actual = super::super::slides_validate::validate_pptx(&bytes).unwrap();
    assert_eq!(actual.slide_count, deck.slides.len() + 1);
    let mut zip = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let names: Vec<String> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
    assert_eq!(
        names
            .iter()
            .filter(|n| n.starts_with("ppt/slides/slide")
                && n.ends_with(".xml")
                && !n.contains("/_rels/"))
            .count(),
        actual.slide_count
    );
    let mut docs = HashMap::new();
    for name in names
        .iter()
        .filter(|n| n.ends_with(".xml") || n.ends_with(".rels"))
    {
        let mut text = String::new();
        zip.by_name(name)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        docs.insert(name.clone(), text);
    }
    assert!(docs["ppt/presentation.xml"].contains("type=\"screen16x9\""));
    assert!(docs["ppt/presentation.xml"].contains("cx=\"12191695\""));
    let all = docs
        .values()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    for text in [
        "全版式验收",
        "真实 OOXML 解包",
        "目录",
        "经营回顾",
        "长要点起点🙂",
        "长要点终点",
        "月度趋势",
        "核心指标",
        "明细表",
        "卡片正文",
        "现场图片",
        "谢谢",
    ] {
        assert!(all.contains(text), "包内缺少文本: {text}");
    }
    assert!(all.contains("a:tbl"));
    let table_slide = docs
        .iter()
        .find(|(n, x)| n.starts_with("ppt/slides/slide") && x.contains("明细表"))
        .unwrap()
        .1;
    assert!(table_slide.matches("sz=\"1400\"").count() >= 20);
    let cards_slide = docs
        .iter()
        .find(|(n, x)| n.starts_with("ppt/slides/slide") && x.contains("阅读卡片"))
        .unwrap()
        .1;
    assert!(cards_slide.matches("sz=\"1800\"").count() >= 4);
    assert!(cards_slide.matches("sz=\"1400\"").count() >= 4);
    assert!(!cards_slide.contains("sz=\"5634\""));
    let kpi_slide = docs
        .iter()
        .find(|(n, x)| n.starts_with("ppt/slides/slide") && x.contains("核心指标"))
        .unwrap()
        .1;
    let kpi_label = kpi_slide
        .split_inclusive("</p:sp>")
        .find(|s| s.contains("Rust 测试通过项"))
        .unwrap();
    assert!(kpi_label.contains("cy=\"685800\"") && kpi_label.contains("sz=\"1600\""));
    assert!(
        kpi_label.contains("val=\"212121\""),
        "KPI 标签需着色: {kpi_label}"
    );
    let chart_slide = docs
        .iter()
        .find(|(n, x)| n.starts_with("ppt/slides/slide") && x.contains("月度趋势"))
        .unwrap()
        .0;
    let footnote = docs[chart_slide]
        .split_inclusive("</p:sp>")
        .find(|shape| shape.contains("单位:项"))
        .unwrap();
    assert!(footnote.contains("val=\"FFFFFF\"") && footnote.contains("val=\"000000\""));
    let chart_rels = format!(
        "ppt/slides/_rels/{}.rels",
        chart_slide.rsplit('/').next().unwrap()
    );
    assert!(docs[&chart_rels].contains("../charts/chart"));
    assert!(
        names
            .iter()
            .any(|n| n.starts_with("ppt/charts/chart") && n.ends_with(".xml"))
    );
    let image_slide = docs
        .iter()
        .find(|(n, x)| n.starts_with("ppt/slides/slide") && x.contains("现场图片"))
        .unwrap()
        .0;
    let image_rels = format!(
        "ppt/slides/_rels/{}.rels",
        image_slide.rsplit('/').next().unwrap()
    );
    assert!(docs[&image_rels].contains("../media/image"));
    assert!(names.iter().any(|n| n.starts_with("ppt/media/image")));
}
