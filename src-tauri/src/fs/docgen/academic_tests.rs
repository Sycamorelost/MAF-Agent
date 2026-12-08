use std::io::{Cursor, Read};

use serde_json::json;

use super::*;

fn reference(id: &str) -> CslItem {
    serde_json::from_value(json!({
        "id": id, "type": "article-journal", "title": format!("Study {id}"),
        "author": [{"family": "Smith", "given": "Jane"}],
        "container-title": "Nature", "volume": "10", "page": "1-5",
        "issued": {"date-parts": [[2024]]}
    }))
    .unwrap()
}

fn document_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
    let mut xml = String::new();
    zip.by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

#[test]
fn academic_auto_detection_and_explicit_override_are_deterministic() {
    let mut req = DocRequest {
        title: "中文实验".into(),
        body: "正文".into(),
        doc_kind: Some("article".into()),
        ..DocRequest::default()
    };
    assert!(academic::enabled(&req));
    assert_eq!(academic::citation_style(&req), CitationStyle::Nature);
    req.citation_style = CitationStyle::Gb7714;
    assert_eq!(academic::citation_style(&req), CitationStyle::Gb7714);
    req.doc_kind = Some("official".into());
    req.template = Some("official".into());
    req.citation_style = CitationStyle::Auto;
    assert!(!academic::enabled(&req));
    assert_eq!(academic::citation_style(&req), CitationStyle::Gb7714);
    req.citation_style = CitationStyle::Nature;
    assert_eq!(academic::citation_style(&req), CitationStyle::Nature);
    req.template = Some("nature-article".into());
    req.toc = None;
    assert!(academic::enabled(&req));
    assert!(!req.want_toc());
}

#[test]
fn nature_citations_are_real_superscript_runs_and_gb7714_stays_bracketed() {
    let mut article = DocRequest {
        title: "学术文章".into(),
        body: "摘要：简短摘要。\n\n## Results\n\n证据 [@b; @a]。\n\n## Methods\n\n实验步骤。\n\n## References".into(),
        doc_kind: Some("article".into()),
        template: Some("paper".into()),
        toc: Some(false),
        references: vec![reference("a"), reference("b")],
        ..DocRequest::default()
    };
    let xml = document_xml(&render(&article).unwrap());
    assert!(xml.contains(r#"w:vertAlign w:val="superscript""#), "{xml}");
    assert!(xml.contains("1–2"), "{xml}");
    assert!(!xml.contains("CITATION:"), "{xml}");
    assert!(xml.contains("1. Smith J. Study b"), "{xml}");

    article.template = Some("official".into());
    article.doc_kind = Some("official".into());
    article.citation_style = CitationStyle::Auto;
    let xml = document_xml(&render(&article).unwrap());
    assert!(!xml.contains("superscript"), "{xml}");
    assert!(xml.contains("[1–2]"), "{xml}");
    assert!(xml.contains("[1] Smith J. Study b[J]"), "{xml}");
    assert_eq!(templates::style_of("official").east_asia, "仿宋_GB2312");
}

#[test]
fn academic_quality_checks_cover_limits_methods_and_figures() {
    let abstract_text = "word ".repeat(201);
    let caption = format!("Figure 1 {}", "detail ".repeat(300));
    let references: String = (1..=51)
        .map(|i| format!("[{i}] Ref {i}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    let req = DocRequest {
        title: "Nature study".into(),
        body: format!(
            "摘要：{abstract_text}\n\n## Methods\n\n![plot](missing.png)\n\n{caption}\n\n## References\n\n{references}"
        ),
        template: Some("nature-article".into()),
        toc: Some(false),
        ..DocRequest::default()
    };
    let warnings = warnings(&req);
    assert!(
        warnings.iter().any(|w| w.contains("200 词")),
        "{warnings:?}"
    );
    assert!(
        warnings.iter().any(|w| w.contains("300 词")),
        "{warnings:?}"
    );
    assert!(
        warnings.iter().any(|w| w.contains("Methods 中不应放置图")),
        "{warnings:?}"
    );
    assert!(warnings.iter().any(|w| w.contains("50 条")), "{warnings:?}");
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("90 mm") && w.contains("180 mm") && w.contains("170 mm")),
        "{warnings:?}"
    );
}

#[test]
fn invalid_academic_tool_arguments_are_rejected() {
    let mut req = DocRequest::default();
    assert!(academic::apply_args(&mut req, &json!({"citation_style": "bad"})).is_err());
    assert!(academic::apply_args(&mut req, &json!({"doc_kind": "diary"})).is_err());
    assert!(academic::apply_args(&mut req, &json!({"references": {"id": "x"}})).is_err());
    academic::apply_args(
        &mut req,
        &json!({
            "bibtex": "@article{imported, title={Imported}, author={Smith, Jane}, year={2026}}"
        }),
    )
    .unwrap();
    assert!(req.references.iter().any(|item| item.id == "imported"));
}

/// S1-4:modeling 走 GB/T 7714,不沿用 Nature 的结构检查。
#[test]
fn modeling_kind_uses_gb7714_without_nature_checks() {
    let mut req = DocRequest {
        title: "建模赛题".into(),
        body: "摘要:…".into(),
        ..DocRequest::default()
    };
    academic::apply_args(&mut req, &json!({"doc_kind": "modeling"})).unwrap();
    assert_eq!(req.doc_kind.as_deref(), Some("modeling"));
    assert!(!academic::enabled(&req));
    assert_eq!(academic::citation_style(&req), CitationStyle::Gb7714);
}

/// S1-4:建模摘要页缺赛题号时 render 直接失败,补齐后可渲染。
#[test]
fn modeling_render_blocks_missing_summary_fields() {
    let mut req = DocRequest {
        title: "建模赛题".into(),
        body: "## 摘要\n\n本文求解。\n\n**关键词**:规划;排产\n\n## 模型评价与推广\n\n…".into(),
        doc_kind: Some("modeling".into()),
        template: Some("modeling".into()),
        toc: Some(false),
        ..DocRequest::default()
    };
    let err = render(&req).unwrap_err();
    assert!(err.contains("赛题号"), "{err}");

    req.meta.problem_id = "A2026".into();
    assert!(render(&req).is_ok());
}
