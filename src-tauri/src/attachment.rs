//! 文档理解管线(迭代 D1.2):按扩展名分类附件并提取纯文本,供 LLM 上下文注入。
//!
//! - docx:docx-rs 解析段落与表格文本
//! - xlsx/xls:calamine 遍历全部 sheet,按行拼 TSV
//! - pdf :pdf-extract 提取文本
//! - text/md/csv/tsv 等:直接按 UTF-8 文本读取(calamine 不支持 csv,故不走表格解析)
//! - 图片 / 其他:不提取(图片走 vision content 注入)

use std::path::Path;

mod meta;
pub use meta::{AttachmentKind, AttachmentMeta, classify, sanitize_name};

/// 单附件提取纯文本的字符预算(H-3,防解压炸弹/恶意文档导致 OOM):
/// 200 万字符(中文约 600 万字节)。docx/xlsx 在拼接过程中按字节闸提前停止,
/// pdf/plain 等库返回全量文本后由 clamp_text 精确截断。
pub const EXTRACT_BUDGET_CHARS: usize = 2_000_000;

/// 过程中的字节闸:按最坏每字符 4 字节估算,保证字符预算上限的内存边界。
const BUDGET_BYTES: usize = EXTRACT_BUDGET_CHARS * 4;

/// 在预算内向输出缓冲追加一行(含换行)。
/// 超过字节闸后按 UTF-8 字符边界回退截断、追加截断标记并置位 capped;
/// capped 一旦为 true,后续调用直接丢弃内容(调用方应尽快结束遍历)。
fn push_line_capped(out: &mut String, line: &str, capped: &mut bool) {
    if *capped {
        return;
    }
    out.push_str(line);
    out.push('\n');
    if out.len() > BUDGET_BYTES {
        let mut cut = BUDGET_BYTES;
        while cut > 0 && !out.is_char_boundary(cut) {
            cut -= 1;
        }
        out.truncate(cut);
        out.push_str("\n…(内容过长已截断)");
        *capped = true;
    }
}

/// 提取附件纯文本。图片/其他类型返回 None(不进入文本注入)。
/// 失败返回 Err(错误信息供前端展示),不会 panic。
pub fn extract_text(path: &Path, kind: AttachmentKind) -> Result<Option<String>, String> {
    match kind {
        AttachmentKind::Docx => extract_docx(path).map(Some),
        AttachmentKind::Xlsx => extract_xlsx(path).map(Some),
        AttachmentKind::Pdf => extract_pdf(path).map(Some),
        // R4:PPTX / EPUB / HTML 复用工作区 file_extract 的同一套解析器,
        // 不再出现「工作区能读、聊天附件读不了」的格式断层。
        AttachmentKind::Pptx => {
            let text = crate::fs::formats::pptx_text(path)?;
            Ok(Some(clamp_text(&text, EXTRACT_BUDGET_CHARS)))
        }
        AttachmentKind::Epub => {
            let text = crate::fs::formats::epub_text(path)?;
            Ok(Some(clamp_text(&text, EXTRACT_BUDGET_CHARS)))
        }
        AttachmentKind::Html => {
            let raw = crate::fs::formats::read_lossy(path)?;
            let text = crate::fs::formats::strip_tags(&raw);
            Ok(Some(clamp_text(text.trim(), EXTRACT_BUDGET_CHARS)))
        }
        AttachmentKind::Text => extract_plain_text(path).map(Some),
        AttachmentKind::Image | AttachmentKind::Other => Ok(None),
    }
}

/// 纯文本类:按 UTF-8 读取(非法字节 lossy 兜底),去掉 BOM 与首尾空白。
fn extract_plain_text(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("读取文本失败: {e}"))?;
    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim_start_matches('\u{feff}').trim();
    // 库层已读全量(文件本身受 20MB 上限约束),这里按字符预算精确截断
    Ok(clamp_text(text, EXTRACT_BUDGET_CHARS))
}

/// docx:读字节 → docx_rs 解析 → 拼接全部段落与表格文本。
fn extract_docx(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("读取 docx 失败: {e}"))?;
    let doc = crate::docx_guard::read(&bytes)?;
    let mut out = String::new();
    let mut capped = false;
    for child in &doc.document.children {
        match child {
            docx_rs::DocumentChild::Paragraph(p) => {
                let line = p.raw_text();
                if !line.trim().is_empty() {
                    push_line_capped(&mut out, &line, &mut capped);
                }
            }
            docx_rs::DocumentChild::Table(t) => {
                let table = table_to_text(t, &mut capped);
                if !table.is_empty() {
                    push_line_capped(&mut out, &table, &mut capped);
                }
            }
            _ => {}
        }
        if capped {
            break;
        }
    }
    Ok(out.trim().to_string())
}

/// 表格 → 文本:每行以制表符连接单元格,单元格内多段落以空格连接。
/// capped 透传文档级预算标志,置位后停止后续行的拼接。
fn table_to_text(table: &docx_rs::Table, capped: &mut bool) -> String {
    let mut out = String::new();
    'rows: for row in &table.rows {
        let docx_rs::TableChild::TableRow(r) = row;
        let cells: Vec<String> = r
            .cells
            .iter()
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
        push_line_capped(&mut out, &cells.join("\t"), capped);
        if *capped {
            break 'rows;
        }
    }
    out.trim_end().to_string()
}

/// xlsx:calamine 自动识别格式,遍历所有 sheet,每行单元格以制表符连接。
fn extract_xlsx(path: &Path) -> Result<String, String> {
    use calamine::{Reader, open_workbook_auto};
    let mut wb = open_workbook_auto(path).map_err(|e| format!("解析表格失败: {e}"))?;
    let mut out = String::new();
    let mut capped = false;
    'sheets: for name in wb.sheet_names().to_vec() {
        if let Ok(range) = wb.worksheet_range(&name) {
            // C3/F5:逐 sheet 输出并标注规模,前端与模型都能保留「哪个表、多少行」的语义
            let (rows, cols) = range.get_size();
            push_line_capped(
                &mut out,
                &format!("# Sheet: {name} ({rows} 行 × {cols} 列)"),
                &mut capped,
            );
            for row in range.rows() {
                let line: Vec<String> = row.iter().map(|c| c.to_string()).collect();
                push_line_capped(&mut out, &line.join("\t"), &mut capped);
                if capped {
                    break 'sheets;
                }
            }
        }
    }
    Ok(out.trim().to_string())
}

/// pdf:逐页提取(C3/F4),每页前置 `【第 N 页】` 标记,供分块保留页码。
/// 无文本层的扫描版 PDF 返回空串(上层据此提示需 OCR / 视觉模型)。
/// 库不提供流式接口,解析阶段无法中途限预算;输入文件已受 20MB 上限约束,
/// 提取后立即按字符预算截断,控制落库/注入规模。
fn extract_pdf(path: &Path) -> Result<String, String> {
    let pages =
        pdf_extract::extract_text_by_pages(path).map_err(|e| format!("解析 pdf 失败: {e}"))?;
    let mut out = String::new();
    for (i, p) in pages.iter().enumerate() {
        let t = p.trim();
        if t.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&format!("【第 {} 页】\n{}\n", i + 1, t));
    }
    Ok(clamp_text(out.trim_end(), EXTRACT_BUDGET_CHARS))
}

/// 截断提取文本(注入与落库共用护栏):最多 max 字符,超出部分截断并追加标记。
pub fn clamp_text(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let truncated: String = text.chars().take(max).collect();
    format!("{truncated}\n…(内容过长已截断)")
}
#[cfg(test)]
#[path = "attachment_tests.rs"]
mod tests;
