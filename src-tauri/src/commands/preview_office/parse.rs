//! 各 Office 格式的结构化解析(纯函数,不做路径解析)。

use std::path::Path;

use super::{
    DocBlock, MAX_BLOCKS, MAX_CHARS, MAX_COLS, MAX_ROWS, MAX_SLIDES, OfficeDoc, Sheet, Slide,
};

pub fn parse_docx(path: &Path, name: &str) -> Result<OfficeDoc, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("读取 docx 失败: {e}"))?;
    let doc = crate::docx_guard::read(&bytes)?;
    let mut blocks: Vec<DocBlock> = Vec::new();
    let mut chars = 0usize;
    let mut truncated = false;

    for child in &doc.document.children {
        if blocks.len() >= MAX_BLOCKS {
            truncated = true;
            break;
        }
        match child {
            docx_rs::DocumentChild::Paragraph(p) => {
                let text = p.raw_text();
                let text = text.trim();
                if text.is_empty() {
                    continue;
                }
                let (frag, cut) = take_chars(text, MAX_CHARS.saturating_sub(chars));
                chars += frag.chars().count();
                blocks.push(DocBlock::Paragraph { text: frag });
                if cut {
                    truncated = true;
                    break;
                }
            }
            docx_rs::DocumentChild::Table(t) => {
                let rows = table_rows(t);
                if !rows.is_empty() {
                    blocks.push(DocBlock::Table { rows });
                }
            }
            _ => {}
        }
    }

    Ok(OfficeDoc::Docx {
        name: name.to_string(),
        blocks,
        truncated,
    })
}

fn table_rows(table: &docx_rs::Table) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for row in &table.rows {
        let docx_rs::TableChild::TableRow(r) = row;
        let cells: Vec<String> = r
            .cells
            .iter()
            .take(MAX_COLS)
            .map(|c| match c {
                docx_rs::TableRowChild::TableCell(cell) => {
                    let mut text = String::new();
                    for content in &cell.children {
                        if let docx_rs::TableCellContent::Paragraph(p) = content {
                            let line = p.raw_text();
                            let line = line.trim();
                            if !line.is_empty() {
                                if !text.is_empty() {
                                    text.push(' ');
                                }
                                text.push_str(line);
                            }
                        }
                    }
                    text
                }
            })
            .collect();
        rows.push(cells);
    }
    rows
}

pub fn parse_xlsx(path: &Path, name: &str) -> Result<OfficeDoc, String> {
    use calamine::{Reader, open_workbook_auto};
    let mut wb = open_workbook_auto(path).map_err(|e| format!("解析表格失败: {e}"))?;
    let names = wb.sheet_names().to_vec();
    let mut sheets = Vec::new();
    let mut truncated = false;

    for sheet_name in names {
        let range = wb
            .worksheet_range(&sheet_name)
            .map_err(|e| format!("读取工作表 {sheet_name} 失败: {e}"))?;
        let (total_rows, total_cols) = range.get_size();
        let mut rows: Vec<Vec<String>> = Vec::new();
        let mut sheet_truncated = false;
        for (i, row) in range.rows().enumerate() {
            if i >= MAX_ROWS {
                sheet_truncated = true;
                break;
            }
            rows.push(row.iter().take(MAX_COLS).map(|c| c.to_string()).collect());
        }
        if total_cols > MAX_COLS {
            sheet_truncated = true;
        }
        truncated |= sheet_truncated;
        sheets.push(Sheet {
            name: sheet_name,
            rows,
            total_rows,
            total_cols,
            truncated: sheet_truncated,
        });
    }

    Ok(OfficeDoc::Xlsx {
        name: name.to_string(),
        sheets,
        truncated,
    })
}

pub fn parse_pptx(path: &Path, name: &str) -> Result<OfficeDoc, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("打开 pptx 失败: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("解析 pptx 失败: {e}"))?;

    // 先收集 slideN.xml 并按数字序排,字符串排序会把 slide10 排在 slide2 前
    let mut entries: Vec<(u32, String)> = Vec::new();
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| format!("读取条目失败: {e}"))?;
        let entry_name = entry
            .name()
            .map_err(|e| format!("读取条目名失败: {e}"))?
            .to_string();
        if entry_name.starts_with("ppt/slides/slide") && entry_name.ends_with(".xml") {
            let num: String = entry_name
                .trim_start_matches("ppt/slides/slide")
                .trim_end_matches(".xml")
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(n) = num.parse::<u32>() {
                entries.push((n, entry_name));
            }
        }
    }
    entries.sort_by_key(|(n, _)| *n);

    let mut slides = Vec::new();
    let mut truncated = false;
    for (n, entry_name) in entries {
        if slides.len() >= MAX_SLIDES {
            truncated = true;
            break;
        }
        let xml = read_zip_text(&mut archive, &entry_name)?;
        let texts = tag_texts(&xml, "t");
        let notes_name = format!("ppt/notesSlides/notesSlide{n}.xml");
        let notes = read_zip_text(&mut archive, &notes_name)
            .map(|x| tag_texts(&x, "t"))
            .unwrap_or_default();
        slides.push(Slide {
            index: slides.len() + 1,
            texts,
            notes,
        });
    }

    if slides.is_empty() {
        return Err("pptx 中没有可读取的幻灯片".into());
    }
    Ok(OfficeDoc::Pptx {
        name: name.to_string(),
        slides,
        truncated,
    })
}

fn read_zip_text(
    archive: &mut zip::ZipArchive<std::fs::File>,
    name: &str,
) -> Result<String, String> {
    let mut entry = archive
        .by_name(name)
        .map_err(|e| format!("读取 {name} 失败: {e}"))?;
    let mut text = String::new();
    use std::io::Read;
    entry
        .read_to_string(&mut text)
        .map_err(|e| format!("读取 {name} 失败: {e}"))?;
    Ok(text)
}

/// 提取指定标签内的全部文本(按 local name 匹配,`<a:t>` 传 "t")。
fn tag_texts(xml: &str, tag: &str) -> Vec<String> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut out = Vec::new();
    let mut inside = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) if e.local_name().as_ref() == tag => inside = true,
            Ok(Event::End(e)) if e.local_name().as_ref() == tag => inside = false,
            Ok(Event::Text(t)) if inside => {
                let raw = t.xml_content(quick_xml::XmlVersion::Implicit1_0);
                let s = quick_xml::escape::unescape(&raw)
                    .map(|c| c.to_string())
                    .unwrap_or_else(|_| raw.to_string());
                if !s.trim().is_empty() {
                    out.push(s);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

/// 取前 budget 个字符;返回(片段, 是否被截断)。
fn take_chars(text: &str, budget: usize) -> (String, bool) {
    let count = text.chars().count();
    if count <= budget {
        return (text.to_string(), false);
    }
    (text.chars().take(budget).collect(), true)
}
