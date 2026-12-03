use serde_json::json;

use super::*;

fn item(id: &str) -> CslItem {
    serde_json::from_value(json!({
        "id": id,
        "type": "article-journal",
        "title": "A useful result",
        "author": [{"family": "Smith", "given": "Jane Anne"}],
        "container-title": "Nature",
        "volume": "123",
        "issue": "4",
        "page": "45-49",
        "issued": {"date-parts": [[2020]]},
        "DOI": "10.1000/test"
    }))
    .unwrap()
}

#[test]
fn nature_formats_authors_journal_volume_and_page_range() {
    let mut value = item("a");
    value.author = (0..6)
        .map(|i| model::CslName {
            family: format!("Family{i}"),
            given: "A B".into(),
            ..model::CslName::default()
        })
        .collect();
    let text = render::render(&value, 2, CitationStyle::Nature);
    assert!(
        text.starts_with("2. Family0 A. B., et al. A useful result."),
        "{text}"
    );
    assert!(
        text.contains("*Nature* **123**(4), 45–49 (2020)."),
        "{text}"
    );
}

#[test]
fn gb7714_formats_books_datasets_and_chinese_author_truncation() {
    let book: CslItem = serde_json::from_value(json!({
        "id": "book", "type": "book", "title": "组合优化",
        "author": [
            {"family": "张", "given": "三"}, {"family": "李", "given": "四"},
            {"family": "王", "given": "五"}, {"family": "赵", "given": "六"}
        ],
        "publisher-place": "北京", "publisher": "科学出版社",
        "issued": {"date-parts": [[2021]]}, "page": "20-30"
    }))
    .unwrap();
    let text = render::render(&book, 1, CitationStyle::Gb7714);
    assert!(
        text.contains("张三, 李四, 王五, 等. 组合优化[M]. 北京: 科学出版社, 2021: 20–30."),
        "{text}"
    );
    let dataset: CslItem = serde_json::from_value(json!({
        "id": "data", "type": "dataset", "title": "Open data",
        "author": [{"literal": "Research Group"}], "archive": "Zenodo",
        "issued": {"date-parts": [[2024]]}, "accessed": {"date-parts": [[2026, 12, 3]]},
        "DOI": "10.5281/example"
    }))
    .unwrap();
    let text = render::render(&dataset, 2, CitationStyle::Gb7714);
    assert!(
        text.contains("[DS/OL]. Zenodo. (2024)[2026-12-03]. https://doi.org/10.5281/example."),
        "{text}"
    );
}

#[test]
fn citation_numbers_follow_first_appearance_and_replace_reference_list() {
    let blocks =
        markdown::parse("正文 [@b; @a]。\n\n图 1 架构 {#fig-a}\n\n## References\n\n[1] old entry");
    let items = vec![item("a"), item("b"), item("c")];
    let (out, warnings) = transform(&blocks, &items, CitationStyle::Nature);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(matches!(&out[0], Block::Paragraph(text) if text.contains("[[CITATION:1–2]]")));
    let refs: Vec<&str> = out
        .iter()
        .filter_map(|b| match b {
            Block::Reference(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(refs.len(), 3);
    assert!(refs[0].starts_with("1. ") && refs[0].contains("A useful result"));
    assert!(
        out.iter()
            .any(|b| matches!(b, Block::Caption(text) if text == "图 1 架构 {#fig-a}"))
    );
}

#[test]
fn inline_numeric_ranges_are_normalized_to_en_dash() {
    // 用户手写的半角连字符区间要统一成与参考文献表一致的短破折号
    let blocks = markdown::parse("正文 [1-3]。");
    let (out, warnings) = transform(&blocks, &[], CitationStyle::Gb7714);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(
        matches!(&out[0], Block::Paragraph(text) if text.contains("[1–3]")),
        "{out:?}"
    );

    let blocks = markdown::parse("正文 [@a; @b; @c]。");
    let items = vec![item("a"), item("b"), item("c")];
    let (out, _) = transform(&blocks, &items, CitationStyle::Gb7714);
    assert!(
        matches!(&out[0], Block::Paragraph(text) if text.contains("[1–3]")),
        "{out:?}"
    );
}

#[test]
fn unknown_citation_is_preserved_and_reported() {
    let blocks = markdown::parse("正文 [@missing]。");
    let (out, warnings) = transform(&blocks, &[item("known")], CitationStyle::Nature);
    assert!(matches!(&out[0], Block::Paragraph(text) if text.contains("[@missing]")));
    assert!(warnings.iter().any(|w| w.contains("missing")));
    let scan = super::super::refs::scan(&out, super::super::style::HeadingNumbering::None);
    let (_, diagnostics) = super::super::refs::resolve_blocks(&out, &scan);
    assert!(!diagnostics.iter().any(|d| d.message.contains("missing")));
}

#[test]
fn imports_bibtex_authors_types_and_nested_values() {
    let source = r#"
    @article{smith2026,
      author = {Smith, Alice and 李, 明},
      title = {A {Nested} Title},
      journal = {Journal of Tests}, year = {2026},
      volume = {8}, number = {2}, pages = {10--20}, doi = {10.1000/test}
    }
    @book{orgbook, author = {{Example Institute}}, title = "Handbook", year = {2024}}
    "#;
    let items = parse_bibtex(source).unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].kind, "article-journal");
    assert_eq!(items[0].author[0].family, "Smith");
    assert_eq!(items[0].author[1].given, "明");
    assert_eq!(items[0].page, "10–20");
    assert_eq!(items[1].author[0].literal, "Example Institute");
    assert_eq!(items[1].year(), Some(2024));
}

#[test]
fn validates_bibtex_doi_and_crossref_shape() {
    assert!(parse_bibtex("@article{x, title={x}").is_err());
    assert_eq!(
        import::normalize_doi("doi:10.1000/abc").unwrap(),
        "10.1000/abc"
    );
    assert!(import::normalize_doi("https://example.com/a").is_err());
    let crossref = json!({"message": {
        "type": "journal-article", "title": ["A title"], "DOI": "10.1000/abc"
    }});
    let item = import::csl_from_crossref(crossref, "10.1000/abc").unwrap();
    assert_eq!(item.kind, "article-journal");
    assert_eq!(item.title, "A title");
}
