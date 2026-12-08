use super::*;

#[test]
fn lookup_supports_ids_aliases_and_chinese() {
    assert_eq!(lookup("paper").unwrap().id, "paper");
    assert_eq!(lookup("论文").unwrap().id, "paper");
    assert_eq!(lookup(" 纪要 ").unwrap().id, "minutes");
    assert!(lookup("unknown").is_none());
}

#[test]
fn detects_official_by_document_number() {
    let t = detect("关于××的请示", "××〔2026〕3 号\n主送机关:…");
    assert_eq!(t.id, "official");
}

#[test]
fn detects_paper_lab_and_summary() {
    assert_eq!(detect("排课问题研究", "摘要:本文…关键词:约束").id, "paper");
    assert_eq!(detect("实验三 排课 CSP", "实验目的:…").id, "lab");
    assert_eq!(detect("9 月工作总结", "完成情况:…").id, "summary");
    assert_eq!(detect("周报", "本周完成若干事项").id, "summary");
}

#[test]
fn unknown_text_falls_back_to_general() {
    assert_eq!(detect("随手记", "今天天气不错").id, "general");
}

#[test]
fn official_style_uses_gb9704_metrics() {
    let s = style_of("official");
    assert_eq!(s.margin_top, 2098);
    assert_eq!(s.margin_bottom, 1984);
    assert_eq!(s.margin_left, 1587);
    assert_eq!(s.margin_right, 1474);
    assert_eq!(s.body_size, 32); // 三号
    assert_eq!(s.fixed_line, Some(560)); // 28 磅,每页 22 行
    assert_eq!(s.east_asia, "仿宋_GB2312");
    assert_eq!(
        s.heading_east_asia_levels.as_ref().unwrap(),
        &["黑体", "楷体_GB2312", "仿宋_GB2312", "仿宋_GB2312"]
    );
    assert_eq!(s.numbering, HeadingNumbering::Official);
}

#[test]
fn registers_thesis_and_book_with_specs() {
    assert_eq!(lookup("thesis").unwrap().id, "thesis");
    assert_eq!(lookup("学位论文").unwrap().id, "thesis");
    assert_eq!(lookup("book").unwrap().id, "book");
    let t = spec_of("thesis");
    assert!(t.native_numbering && t.sectioned && t.declaration_page);
    assert!(t.cover_fields.contains(&"指导教师"));
    let b = spec_of("book");
    assert!(b.chapter_list && b.chapter_first_page);
    assert!(!b.declaration_page);
    // 旧模板参数不受影响
    assert!(!spec_of("paper").native_numbering);
    assert!(!spec_of("general").sectioned);
}

/// S1-4:建模模板必须可查、十节骨架完整,且摘要页字段化配置生效。
#[test]
fn registers_modeling_template_with_nine_sections() {
    let t = lookup("modeling").expect("缺少 modeling 模板");
    assert_eq!(t.id, "modeling");
    assert_eq!(lookup("数学建模").unwrap().id, "modeling");
    assert_eq!(lookup("建模").unwrap().id, "modeling");
    assert_eq!(t.skeleton.len(), 10, "{:?}", t.skeleton);
    for section in [
        "摘要",
        "问题重述",
        "模型假设",
        "符号说明",
        "模型建立与求解",
        "结果检验",
        "敏感性分析",
        "模型评价与推广",
        "参考文献",
        "附录",
    ] {
        assert!(t.skeleton.contains(&section), "缺少小节:{section}");
    }
    assert!(spec_of("modeling").cover_fields.contains(&"赛题号"));
    assert_eq!(style_of("modeling").numbering, HeadingNumbering::Academic);
}

#[test]
fn paper_and_lab_styles_keep_academic_metrics() {
    let p = style_of("paper");
    assert_eq!(p.body_size, 24);
    assert_eq!(p.numbering, HeadingNumbering::Academic);
    let l = style_of("lab");
    assert!(l.three_line);
    assert_eq!(l.numbering, HeadingNumbering::Official);
}
