use super::*;
use std::path::PathBuf;

/// 测试临时目录:项目 target/test-tmp(D 盘合规),用例各自建子目录。
fn tmp_dir(case: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("test-tmp")
        .join(case);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn classify_by_extension() {
    assert_eq!(classify("报告.DOCX"), AttachmentKind::Docx);
    assert_eq!(classify("data.xlsx"), AttachmentKind::Xlsx);
    assert_eq!(classify("old.xls"), AttachmentKind::Xlsx);
    assert_eq!(classify("a.csv"), AttachmentKind::Text);
    assert_eq!(classify("data.tsv"), AttachmentKind::Text);
    assert_eq!(classify("paper.pdf"), AttachmentKind::Pdf);
    assert_eq!(classify("截图.PNG"), AttachmentKind::Image);
    assert_eq!(classify("photo.jpeg"), AttachmentKind::Image);
    assert_eq!(classify("notes.txt"), AttachmentKind::Text);
    assert_eq!(classify("readme.md"), AttachmentKind::Text);
    assert_eq!(classify("README.MD"), AttachmentKind::Text);
    assert_eq!(classify("config.yaml"), AttachmentKind::Text);
    assert_eq!(classify("deck.pptx"), AttachmentKind::Pptx);
    assert_eq!(classify("book.epub"), AttachmentKind::Epub);
    assert_eq!(classify("page.HTML"), AttachmentKind::Html);
    assert_eq!(classify("page.htm"), AttachmentKind::Html);
    assert_eq!(classify("noext"), AttachmentKind::Other);
}

#[test]
fn text_and_markdown_extract() {
    let dir = tmp_dir("text");
    let txt = dir.join("notes.txt");
    std::fs::write(&txt, "\u{feff}  纯文本内容\n第二行  ").unwrap();
    let text = extract_text(&txt, classify("notes.txt")).unwrap().unwrap();
    assert_eq!(text, "纯文本内容\n第二行");

    let md = dir.join("readme.md");
    std::fs::write(&md, "# 标题\n\n- 列表项\n").unwrap();
    let text = extract_text(&md, classify("readme.md")).unwrap().unwrap();
    assert!(
        text.contains("# 标题") && text.contains("- 列表项"),
        "got: {text}"
    );
}

#[test]
fn csv_extract_as_text() {
    let dir = tmp_dir("csv");
    let path = dir.join("data.csv");
    std::fs::write(&path, "姓名,分数\n张三,95\n李四,88\n").unwrap();
    // csv 不走 calamine,而是按文本读取
    assert_eq!(classify("data.csv"), AttachmentKind::Text);
    let text = extract_text(&path, AttachmentKind::Text).unwrap().unwrap();
    assert!(text.contains("姓名,分数"), "got: {text}");
    assert!(text.contains("张三,95"));
    assert!(text.contains("李四,88"));
}

#[test]
fn clamp_text_truncates() {
    assert_eq!(clamp_text("abc", 10), "abc");
    let long = "x".repeat(5000);
    let out = clamp_text(&long, 100);
    assert!(out.chars().count() < 120);
    assert!(out.contains("已截断"));
}

#[test]
fn docx_roundtrip() {
    // 用 docx-rs 程序化生成 docx 再解析
    let dir = tmp_dir("docx");
    let path = dir.join("sample.docx");
    let doc = docx_rs::Docx::new()
        .add_paragraph(
            docx_rs::Paragraph::new()
                .add_run(docx_rs::Run::new().add_text("会议纪要:项目里程碑确认")),
        )
        .add_paragraph(
            docx_rs::Paragraph::new().add_run(docx_rs::Run::new().add_text("第二阶段下月启动")),
        )
        .build();
    let mut buf = std::io::Cursor::new(Vec::new());
    doc.pack(&mut buf).unwrap();
    std::fs::write(&path, buf.into_inner()).unwrap();

    let text = extract_text(&path, AttachmentKind::Docx).unwrap().unwrap();
    assert!(text.contains("会议纪要:项目里程碑确认"), "got: {text}");
    assert!(text.contains("第二阶段下月启动"));
}

#[test]
fn docx_extract_table() {
    // 段落 + 表格混排:表格行以制表符连接,单元格文本应被提取
    let dir = tmp_dir("docx-table");
    let path = dir.join("table.docx");
    let table = docx_rs::Table::new(vec![
        docx_rs::TableRow::new(vec![
            docx_rs::TableCell::new().add_paragraph(
                docx_rs::Paragraph::new().add_run(docx_rs::Run::new().add_text("姓名")),
            ),
            docx_rs::TableCell::new().add_paragraph(
                docx_rs::Paragraph::new().add_run(docx_rs::Run::new().add_text("分数")),
            ),
        ]),
        docx_rs::TableRow::new(vec![
            docx_rs::TableCell::new().add_paragraph(
                docx_rs::Paragraph::new().add_run(docx_rs::Run::new().add_text("张三")),
            ),
            docx_rs::TableCell::new().add_paragraph(
                docx_rs::Paragraph::new().add_run(docx_rs::Run::new().add_text("95")),
            ),
        ]),
    ]);
    let doc = docx_rs::Docx::new()
        .add_paragraph(docx_rs::Paragraph::new().add_run(docx_rs::Run::new().add_text("成绩表")))
        .add_table(table)
        .build();
    let mut buf = std::io::Cursor::new(Vec::new());
    doc.pack(&mut buf).unwrap();
    std::fs::write(&path, buf.into_inner()).unwrap();

    let text = extract_text(&path, AttachmentKind::Docx).unwrap().unwrap();
    assert!(text.contains("成绩表"), "got: {text}");
    assert!(text.contains("姓名\t分数"), "got: {text}");
    assert!(text.contains("张三\t95"), "got: {text}");
}

#[test]
fn xlsx_extract_all_sheets() {
    // 用 rust_xlsxwriter 程序化生成 xlsx 再解析
    let dir = tmp_dir("xlsx");
    let path = dir.join("data.xlsx");
    let mut wb = rust_xlsxwriter::Workbook::new();
    let ws = wb.add_worksheet().set_name("成绩").unwrap();
    ws.write_string(0, 0, "姓名").unwrap();
    ws.write_string(0, 1, "分数").unwrap();
    ws.write_string(1, 0, "张三").unwrap();
    ws.write_number(1, 1, 95.0).unwrap();
    wb.save(&path).unwrap();

    let text = extract_text(&path, AttachmentKind::Xlsx).unwrap().unwrap();
    assert!(text.contains("# Sheet: 成绩"), "got: {text}");
    assert!(text.contains("姓名"));
    assert!(text.contains("张三"));
    assert!(text.contains("95"));
}

/// 程序化构造一个带正确 xref 表的最小 PDF(内容流输出 "Hello PDF")。
fn minimal_pdf_bytes() -> Vec<u8> {
    let objs: Vec<String> = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".into(),
            {
                let stream = "BT /F1 24 Tf 100 700 Td (Hello PDF) Tj ET";
                format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len())
            }
            ,
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        ];
    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (i, body) in objs.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{}\nendobj\n", i + 1, body));
    }
    let xref_pos = pdf.len();
    pdf.push_str(&format!("xref\n0 {}\n", objs.len() + 1));
    pdf.push_str("0000000000 65535 f \n");
    for off in &offsets {
        pdf.push_str(&format!("{:010} 00000 n \n", off));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF",
        objs.len() + 1,
        xref_pos
    ));
    pdf.into_bytes()
}

#[test]
fn pdf_extract_text() {
    let dir = tmp_dir("pdf");
    let path = dir.join("hello.pdf");
    std::fs::write(&path, minimal_pdf_bytes()).unwrap();

    let text = extract_text(&path, AttachmentKind::Pdf).unwrap().unwrap();
    assert!(text.contains("Hello PDF"), "got: {text}");
}

#[test]
fn html_extract_strips_tags() {
    let dir = tmp_dir("html");
    let path = dir.join("page.html");
    std::fs::write(
        &path,
        "<html><head><title>标题</title></head><body><h1>主标题</h1><p>正文段落</p></body></html>",
    )
    .unwrap();
    let text = extract_text(&path, AttachmentKind::Html).unwrap().unwrap();
    assert!(text.contains("标题"), "got: {text}");
    assert!(text.contains("主标题"), "got: {text}");
    assert!(text.contains("正文段落"), "got: {text}");
    assert!(!text.contains("<html>"), "got: {text}");
    assert!(!text.contains("<script>"), "got: {text}");
}

#[test]
fn image_and_other_not_extracted() {
    let dir = tmp_dir("img");
    let path = dir.join("a.png");
    std::fs::write(&path, b"\x89PNG\r\n\x1a\n").unwrap();
    assert_eq!(extract_text(&path, AttachmentKind::Image).unwrap(), None);
    assert_eq!(extract_text(&path, AttachmentKind::Other).unwrap(), None);
}
