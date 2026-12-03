//! Office 预览解析测试 —— 用真实生成的文件验证 DTO,不以 mock 冒充。

use super::parse::{parse_docx, parse_pptx, parse_xlsx};
use super::{MAX_ROWS, OfficeDoc};

fn tmp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("maf-office-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_zip(path: &std::path::Path, files: &[(&str, &str)]) {
    use std::io::Write;
    let file = std::fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    for (name, body) in files {
        zip.start_file(*name, opts).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

#[test]
fn docx_keeps_paragraphs_and_table_structure() {
    let dir = tmp_dir("docx");
    let path = dir.join("a.docx");
    let table = docx_rs::Table::new(vec![docx_rs::TableRow::new(vec![
        docx_rs::TableCell::new()
            .add_paragraph(docx_rs::Paragraph::new().add_run(docx_rs::Run::new().add_text("姓名"))),
        docx_rs::TableCell::new()
            .add_paragraph(docx_rs::Paragraph::new().add_run(docx_rs::Run::new().add_text("分数"))),
    ])]);
    let doc = docx_rs::Docx::new()
        .add_paragraph(docx_rs::Paragraph::new().add_run(docx_rs::Run::new().add_text("标题行")))
        .add_table(table)
        .build();
    let mut buf = std::io::Cursor::new(Vec::new());
    doc.pack(&mut buf).unwrap();
    std::fs::write(&path, buf.into_inner()).unwrap();

    let OfficeDoc::Docx {
        blocks, truncated, ..
    } = parse_docx(&path, "a.docx").unwrap()
    else {
        panic!("应解析为 docx");
    };
    assert!(!truncated);
    assert_eq!(blocks.len(), 2);
    match &blocks[0] {
        super::DocBlock::Paragraph { text } => assert!(text.contains("标题行"), "got: {text}"),
        _ => panic!("首块应为段落"),
    }
    match &blocks[1] {
        super::DocBlock::Table { rows } => {
            assert_eq!(rows[0], vec!["姓名".to_string(), "分数".to_string()]);
        }
        _ => panic!("第二块应为表格"),
    }
}

#[test]
fn xlsx_returns_all_sheets_with_totals() {
    let dir = tmp_dir("xlsx");
    let path = dir.join("b.xlsx");
    let mut wb = rust_xlsxwriter::Workbook::new();
    let s1 = wb.add_worksheet().set_name("成绩").unwrap();
    s1.write_string(0, 0, "姓名").unwrap();
    s1.write_string(1, 0, "张三").unwrap();
    s1.write_number(1, 1, 95.0).unwrap();
    let s2 = wb.add_worksheet().set_name("说明").unwrap();
    s2.write_string(0, 0, "备注").unwrap();
    wb.save(&path).unwrap();

    let OfficeDoc::Xlsx { sheets, .. } = parse_xlsx(&path, "b.xlsx").unwrap() else {
        panic!("应解析为 xlsx");
    };
    assert_eq!(sheets.len(), 2);
    assert_eq!(sheets[0].name, "成绩");
    assert_eq!(sheets[0].rows[1][0], "张三");
    assert!(sheets[0].total_cols >= 2);
    assert!(!sheets[0].truncated);
    assert_eq!(sheets[1].name, "说明");
}

#[test]
fn xlsx_marks_row_truncation() {
    let dir = tmp_dir("xlsx-cap");
    let path = dir.join("big.xlsx");
    let mut wb = rust_xlsxwriter::Workbook::new();
    let ws = wb.add_worksheet().set_name("长表").unwrap();
    for r in 0..(MAX_ROWS + 20) {
        ws.write_number(r as u32, 0, r as f64).unwrap();
    }
    wb.save(&path).unwrap();

    let OfficeDoc::Xlsx {
        sheets, truncated, ..
    } = parse_xlsx(&path, "big.xlsx").unwrap()
    else {
        panic!("应解析为 xlsx");
    };
    assert!(truncated, "超过行上限必须标记截断");
    assert_eq!(sheets[0].rows.len(), MAX_ROWS);
    assert!(sheets[0].total_rows > MAX_ROWS);
}

#[test]
fn pptx_preserves_slide_order_and_notes() {
    let dir = tmp_dir("pptx");
    let path = dir.join("c.pptx");
    write_zip(
        &path,
        &[
            (
                "ppt/slides/slide1.xml",
                r#"<p:sld><a:p><a:r><a:t>第一页标题</a:t></a:r></a:p></p:sld>"#,
            ),
            (
                "ppt/slides/slide2.xml",
                r#"<p:sld><a:p><a:r><a:t>第二页正文</a:t></a:r></a:p></p:sld>"#,
            ),
            (
                "ppt/slides/slide10.xml",
                r#"<p:sld><a:p><a:r><a:t>第十页</a:t></a:r></a:p></p:sld>"#,
            ),
            (
                "ppt/notesSlides/notesSlide1.xml",
                r#"<p:notes><a:p><a:r><a:t>演讲备注</a:t></a:r></a:p></p:notes>"#,
            ),
        ],
    );

    let OfficeDoc::Pptx { slides, .. } = parse_pptx(&path, "c.pptx").unwrap() else {
        panic!("应解析为 pptx");
    };
    assert_eq!(slides.len(), 3);
    assert_eq!(slides[0].texts, vec!["第一页标题".to_string()]);
    assert_eq!(slides[1].texts, vec!["第二页正文".to_string()]);
    assert_eq!(
        slides[2].texts,
        vec!["第十页".to_string()],
        "必须按数字序而非字典序"
    );
    assert_eq!(slides[0].notes, vec!["演讲备注".to_string()]);
    assert_eq!(slides[0].index, 1);
    assert_eq!(slides[2].index, 3);
}

#[test]
fn corrupt_docx_returns_error() {
    let dir = tmp_dir("corrupt");
    let path = dir.join("bad.docx");
    std::fs::write(&path, b"not a zip at all").unwrap();
    assert!(parse_docx(&path, "bad.docx").is_err());
}
