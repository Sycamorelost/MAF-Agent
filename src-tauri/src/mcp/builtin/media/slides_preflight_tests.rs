use super::*;
use crate::mcp::builtin::media::chart::ChartStyle;
use crate::mcp::builtin::media::slides::Card;
use crate::mcp::builtin::media::slides_theme::{BODY_2COL_PT, BODY_PT};

fn slide(title: &str, bullets: Vec<String>) -> Slide {
    Slide {
        title: title.into(),
        bullets,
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
        body_pt: BODY_PT,
    }
}

fn cards_slide(count: usize, text: &str) -> Slide {
    let mut s = slide("读书卡片", Vec::new());
    s.layout = Layout::Cards;
    s.cards = (0..count)
        .map(|i| Card {
            title: format!("卡片{i}"),
            text: text.into(),
        })
        .collect();
    s
}

#[test]
fn estimates_width_by_char_class() {
    assert_eq!(text_em("中文"), 2.0);
    assert!((text_em("abc") - 1.65).abs() < 1e-9);
    assert!((text_em("123") - 1.5).abs() < 1e-9);
    assert!(lines_of("短句", BODY_PT) >= 1);
}

#[test]
fn splits_overflowing_bullets_without_losing_text() {
    let many: Vec<String> = (0..10)
        .map(|i| format!("要点{i}{}", "很长的说明文字".repeat(14)))
        .collect();
    let original = many.concat();
    let (out, report) = run(&[slide("超长页", many)], "corporate");
    assert!(out.len() > 1);
    assert_eq!(
        out.iter()
            .flat_map(|s| &s.bullets)
            .cloned()
            .collect::<String>(),
        original
    );
    assert!(!report.page_split.is_empty());
    assert!(report.diagnostics.is_empty());
}

#[test]
fn one_long_bullet_continues_at_utf8_boundaries() {
    let text = format!("前缀🙂{}后缀", "长要点".repeat(700));
    let (out, report) = run(&[slide("长句", vec![text.clone()])], "corporate");
    assert!(out.len() > 1);
    assert_eq!(
        out.iter()
            .flat_map(|s| &s.bullets)
            .cloned()
            .collect::<String>(),
        text
    );
    assert!(report.diagnostics.is_empty());
}

#[test]
fn two_col_and_image_right_use_real_capacity() {
    for layout in [Layout::TwoCol, Layout::ImageRight] {
        let mut s = slide("分栏", vec!["分栏内容".repeat(100); 3]);
        s.layout = layout;
        s.body_pt = if layout == Layout::TwoCol {
            BODY_2COL_PT
        } else {
            17
        };
        s.image = (layout == Layout::ImageRight).then(|| "qa.png".into());
        let original = s.bullets.concat();
        let (out, report) = run(&[s], "corporate");
        assert!(out.len() > 1);
        assert_eq!(
            out.iter()
                .flat_map(|s| &s.bullets)
                .cloned()
                .collect::<String>(),
            original
        );
        assert!(report.diagnostics.is_empty());
    }
}

#[test]
fn keeps_short_page_unchanged() {
    let (out, report) = run(&[slide("简短", vec!["一条要点".into()])], "corporate");
    assert_eq!(out.len(), 1);
    assert!(report.diagnostics.is_empty());
    assert!(report.warnings.is_empty());
}

#[test]
fn splits_cards_beyond_one_page_without_losing_any() {
    let (out, report) = run(&[cards_slide(8, "要点")], "corporate");
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].cards.len(), CARDS_PER_PAGE);
    assert_eq!(out[1].cards.len(), CARDS_PER_PAGE);
    assert!(out[1].title.ends_with("（续）"));
    assert_eq!(report.page_split, vec![(1, 1)]);
    assert!(report.diagnostics.is_empty());
    assert_eq!(
        out.iter().flat_map(|s| s.cards.iter()).count(),
        8,
        "续页拆分会丢掉卡片"
    );
}

#[test]
fn warns_when_card_text_exceeds_capacity() {
    let (out, report) = run(&[cards_slide(1, &"长".repeat(200))], "corporate");
    assert_eq!(out.len(), 1);
    assert!(
        report.warnings.iter().any(|w| w.contains("卡片正文")),
        "告警:{:?}",
        report.warnings
    );
}
