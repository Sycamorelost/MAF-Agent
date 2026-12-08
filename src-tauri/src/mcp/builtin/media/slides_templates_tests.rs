use super::*;
use crate::mcp::builtin::media::chart::ChartStyle;
use crate::mcp::builtin::media::slides::{Card, Kpi, Quote, SlideChart};

fn slide(layout: Layout) -> Slide {
    Slide {
        title: "页".into(),
        bullets: vec![],
        image: None,
        notes: None,
        layout,
        table: None,
        kpis: vec![],
        chart: None,
        chart_style: ChartStyle::Native,
        raster_chart: None,
        diagram: None,
        cards: Vec::new(),
        quote: None,
        formula_note: None,
        body_pt: 18,
    }
}

fn text_slide(title: &str, bullet: &str) -> Slide {
    let mut s = slide(Layout::Bullets);
    s.title = title.into();
    s.bullets = vec![bullet.into()];
    s
}

#[test]
fn lookup_supports_chinese_aliases() {
    assert_eq!(lookup("组会").unwrap().id, "group-meeting");
    assert_eq!(lookup("答辩").unwrap().theme, "academic");
    assert_eq!(lookup("数据分析").unwrap().id, "data-analysis");
    assert!(lookup("unknown").is_none());
}

#[test]
fn lookup_extended_scenarios() {
    assert_eq!(lookup("授课").unwrap().id, "lecture");
    assert_eq!(lookup("路演").unwrap().id, "pitch");
    assert_eq!(lookup("培训").unwrap().id, "training");
    assert_eq!(lookup("pitch").unwrap().theme, "vibrant");
}

#[test]
fn lecture_requires_practice_answer() {
    let t = lookup("lecture").unwrap();
    let slides = vec![text_slide("练习", "完成课后习题")];
    let err = t.validate(None, &slides).unwrap_err();
    assert!(err.contains("答案"), "错误信息:{err}");
    assert!(err.contains("授课课件"), "错误信息:{err}");
    let ok = vec![
        text_slide("练习", "完成课后习题"),
        text_slide("参考答案", "答案见第 3 页"),
    ];
    assert!(t.validate(None, &ok).is_ok());
}

#[test]
fn pitch_and_training_contracts() {
    let pitch = lookup("pitch").unwrap();
    assert!(
        pitch
            .validate(None, &[text_slide("问题", "用户痛点")])
            .unwrap_err()
            .contains("方案")
    );
    let training = lookup("training").unwrap();
    assert!(
        training
            .validate(None, &[text_slide("目标", "学习目标")])
            .unwrap_err()
            .contains("步骤")
    );
}

#[test]
fn warns_on_missing_chart_and_pages() {
    let t = lookup("defense").unwrap();
    let warns = t.warnings(&[slide(Layout::Bullets)]);
    assert!(warns.iter().any(|w| w.contains("页数")));
    assert!(warns.iter().any(|w| w.contains("图表")));
    assert!(warns.iter().any(|w| w.contains("表格")));
    // 老模板不阻断
    assert!(t.validate(None, &[slide(Layout::Bullets)]).is_ok());
}

#[test]
fn no_warning_when_template_satisfied() {
    let t = lookup("group-meeting").unwrap();
    let mut s = slide(Layout::Chart);
    s.chart = Some(SlideChart {
        kind: "bar".into(),
        title: String::new(),
        categories: vec!["a".into()],
        series: vec![("s".into(), vec![1.0])],
        unit: String::new(),
        source: String::new(),
    });
    s.kpis = vec![Kpi {
        value: "1".into(),
        label: "指标".into(),
    }];
    let mut closing = slide(Layout::Closing);
    closing.title = "讨论".into();
    let mut slides = vec![s, closing];
    while slides.len() < t.min_pages {
        slides.insert(slides.len() - 1, slide(Layout::Bullets));
    }
    assert!(t.warnings(&slides).is_empty());
}

#[test]
fn reading_notes_needs_author_chapter_cards_and_source() {
    assert_eq!(lookup("读书笔记").unwrap().id, "reading-notes");
    let t = lookup("reading-notes").unwrap();
    // 只有章节:作者、卡片、摘录都缺
    let err = t
        .validate(None, &[text_slide("第一章 绪论", "章节要点")])
        .unwrap_err();
    assert!(err.contains("作者"), "错误信息:{err}");

    let mut cards = slide(Layout::Cards);
    cards.title = "第一章 核心概念".into();
    cards.cards = vec![Card {
        title: "关键概念".into(),
        text: "一句话定义".into(),
    }];
    let mut quote = slide(Layout::Quote);
    quote.title = "金句摘录".into();
    quote.quote = Some(Quote {
        text: "原文摘抄".into(),
        source: "第 12 页".into(),
    });
    // 作者只写在封面副标题也应通过
    let ok = vec![text_slide("第一章 目录", "章节概览"), cards.clone(), quote];
    assert!(t.validate(Some("某某 著"), &ok).is_ok());

    // 摘录缺少页码/来源时阻断,提示要写清出处
    let mut no_source = slide(Layout::Quote);
    no_source.quote = Some(Quote {
        text: "原文摘抄".into(),
        source: String::new(),
    });
    let err = t
        .validate(
            Some("某某 著"),
            &[text_slide("第一章", "章节"), cards, no_source],
        )
        .unwrap_err();
    assert!(err.contains("摘录"), "错误信息:{err}");
}
